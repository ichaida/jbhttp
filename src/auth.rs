use crate::env::{AuthConfig, OAuth2GrantType};
use crate::error::{JbHttpError, Result};
use base64::Engine;
use regex::Regex;
use reqwest::ClientBuilder;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct CachedToken {
    pub access_token: String,
    pub id_token: Option<String>,
    pub expires_at: Option<Instant>,
}

impl CachedToken {
    fn is_valid(&self) -> bool {
        match self.expires_at {
            None => true,
            Some(exp) => Instant::now() + Duration::from_secs(15) < exp,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AuthTokenManager {
    cache: HashMap<String, CachedToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthTokenKind {
    AccessToken,
    IdToken,
}

#[derive(Debug, Clone)]
pub struct AuthPlaceholder {
    /// Exact inner expression inside `{{...}}`, e.g. `$auth.token("my-oauth")`
    pub key: String,
    pub auth_id: String,
    pub kind: AuthTokenKind,
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default)]
    id_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
}

impl AuthTokenManager {
    /// Collect all cached secret tokens so they can be redacted from logs/history.
    pub fn active_token_secrets(&self) -> Vec<String> {
        let mut secrets = Vec::new();
        for tok in self.cache.values() {
            if !tok.access_token.is_empty() {
                secrets.push(tok.access_token.clone());
            }
            if let Some(id) = &tok.id_token {
                if !id.is_empty() {
                    secrets.push(id.clone());
                }
            }
        }
        secrets
    }

    /// Acquire (or return cached) OAuth 2.0 token for `auth_id`.
    pub async fn get_token(
        &mut self,
        cache_scope: &str,
        auth_id: &str,
        cfg: &AuthConfig,
        insecure: bool,
    ) -> Result<CachedToken> {
        let cache_key = format!("{cache_scope}::{auth_id}");
        if let Some(existing) = self.cache.get(&cache_key) {
            if existing.is_valid() {
                return Ok(existing.clone());
            }
        }

        let token = fetch_oauth2_token(auth_id, cfg, insecure).await?;
        self.cache.insert(cache_key, token.clone());
        Ok(token)
    }
}

/// Find all `{{$auth.token("id")}}` and `{{$auth.idToken("id")}}` placeholders in `text`.
pub fn find_auth_placeholders(text: &str) -> Vec<AuthPlaceholder> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r#"\{\{\s*(\$auth\.(token|idToken)\(\s*["']([^"']+)["']\s*\))\s*\}\}"#)
            .expect("valid auth regex")
    });

    let mut out = Vec::new();
    for caps in re.captures_iter(text) {
        let key = caps.get(1).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
        let kind = match caps.get(2).map(|m| m.as_str()) {
            Some("idToken") => AuthTokenKind::IdToken,
            _ => AuthTokenKind::AccessToken,
        };
        let auth_id = caps.get(3).map(|m| m.as_str().to_string()).unwrap_or_default();
        if !key.is_empty() && !auth_id.is_empty() && !out.iter().any(|p: &AuthPlaceholder| p.key == key) {
            out.push(AuthPlaceholder { key, auth_id, kind });
        }
    }
    out
}

async fn fetch_oauth2_token(
    auth_id: &str,
    cfg: &AuthConfig,
    insecure: bool,
) -> Result<CachedToken> {
    if !cfg.auth_type.eq_ignore_ascii_case("oauth2") {
        return Err(JbHttpError::Env(format!(
            "Unsupported Security.Auth '{auth_id}' type '{}' (supported: OAuth2)",
            cfg.auth_type
        )));
    }

    let token_url = cfg.token_url.as_deref().ok_or_else(|| {
        JbHttpError::Env(format!(
            "Security.Auth '{auth_id}' is missing required 'Token URL'"
        ))
    })?;

    let mut builder = ClientBuilder::new().timeout(Duration::from_secs(30));
    if insecure {
        builder = builder.danger_accept_invalid_certs(true);
    }
    let client = builder
        .build()
        .map_err(|e| JbHttpError::Http(format!("Failed to build OAuth2 client: {e}")))?;

    let mut form: Vec<(String, String)> = Vec::new();
    match cfg.grant_type {
        OAuth2GrantType::ClientCredentials => {
            form.push(("grant_type".to_string(), "client_credentials".to_string()));
        }
        OAuth2GrantType::Password => {
            form.push(("grant_type".to_string(), "password".to_string()));
            if let Some(u) = &cfg.username {
                form.push(("username".to_string(), u.clone()));
            }
            if let Some(p) = &cfg.password {
                form.push(("password".to_string(), p.clone()));
            }
        }
    }

    if let Some(scope) = &cfg.scope {
        if !scope.is_empty() {
            form.push(("scope".to_string(), scope.clone()));
        }
    }

    let mut req = client.post(token_url);
    if cfg.credentials_in_basic_header {
        let id = cfg.client_id.as_deref().unwrap_or("");
        let secret = cfg.client_secret.as_deref().unwrap_or("");
        let encoded =
            base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}").as_bytes());
        req = req.header("Authorization", format!("Basic {encoded}"));
    } else {
        if let Some(id) = &cfg.client_id {
            form.push(("client_id".to_string(), id.clone()));
        }
        if let Some(secret) = &cfg.client_secret {
            form.push(("client_secret".to_string(), secret.clone()));
        }
    }

    let resp = req
        .form(&form)
        .send()
        .await
        .map_err(|e| JbHttpError::Http(format!("OAuth2 token request for '{auth_id}' failed: {e}")))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| JbHttpError::Http(format!("Failed reading OAuth2 token response: {e}")))?;

    if !status.is_success() {
        return Err(JbHttpError::Http(format!(
            "OAuth2 token endpoint for '{auth_id}' returned HTTP {status}: {text}"
        )));
    }

    let parsed: OAuthTokenResponse = serde_json::from_str(&text).map_err(|e| {
        JbHttpError::Http(format!(
            "Invalid OAuth2 JSON response for '{auth_id}': {e}"
        ))
    })?;

    Ok(CachedToken {
        access_token: parsed.access_token,
        id_token: parsed.id_token,
        expires_at: parsed
            .expires_in
            .map(|secs| Instant::now() + Duration::from_secs(secs)),
    })
}
