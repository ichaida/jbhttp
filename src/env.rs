use crate::error::{JbHttpError, Result};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// SSL/TLS settings supported inside `http-client.private.env.json` under `"SSLConfiguration"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslConfig {
    pub verify_host_certificate: bool,
    pub client_certificate: Option<CertSpec>,
    pub client_certificate_key: Option<CertSpec>,
    pub has_certificate_passphrase: bool,
    pub passphrase: Option<String>,
}

impl Default for SslConfig {
    fn default() -> Self {
        Self {
            verify_host_certificate: true,
            client_certificate: None,
            client_certificate_key: None,
            has_certificate_passphrase: false,
            passphrase: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertSpec {
    pub path: String,
    pub format: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OAuth2GrantType {
    #[default]
    ClientCredentials,
    Password,
}

/// JetBrains `Security.Auth.<id>` configuration (merged from public + private env files).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthConfig {
    pub auth_type: String,
    pub grant_type: OAuth2GrantType,
    pub token_url: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub scope: Option<String>,
    /// `true` if `Client Credentials` is `"basic"`, `false` for `"in body"` (default).
    pub credentials_in_basic_header: bool,
}

/// All loaded environments from `http-client.env.json` and `http-client.private.env.json`.
#[derive(Debug, Clone, Default)]
pub struct EnvStore {
    pub public_path: Option<PathBuf>,
    pub private_path: Option<PathBuf>,
    /// env_name -> (key -> stringified value)
    pub public_envs: IndexMap<String, IndexMap<String, String>>,
    pub private_envs: IndexMap<String, IndexMap<String, String>>,
    /// env_name -> SSLConfiguration (from private env file)
    pub ssl_configs: IndexMap<String, SslConfig>,
    /// env_name -> (auth_id -> AuthConfig) from public env file
    pub public_auth: IndexMap<String, IndexMap<String, AuthConfig>>,
    /// env_name -> (auth_id -> AuthConfig) from private env file
    pub private_auth: IndexMap<String, IndexMap<String, AuthConfig>>,
}

impl EnvStore {
    /// Discover `http-client.env.json` and `http-client.private.env.json` starting from `start_dir`
    /// and walking up parent directories, or load explicit paths when provided.
    pub fn load(
        start_dir: &Path,
        explicit_public: Option<&Path>,
        explicit_private: Option<&Path>,
    ) -> Result<Self> {
        let mut store = Self::default();

        let pub_path = match explicit_public {
            Some(p) => Some(p.to_path_buf()),
            None => find_upwards(start_dir, "http-client.env.json"),
        };

        let priv_path = match explicit_private {
            Some(p) => Some(p.to_path_buf()),
            None => find_upwards(start_dir, "http-client.private.env.json"),
        };

        if let Some(path) = explicit_public {
            store.load_public_file(path)?;
            store.public_path = Some(path.to_path_buf());
        } else if let Some(path) = pub_path {
            if path.exists() {
                store.load_public_file(&path)?;
                store.public_path = Some(path);
            }
        }

        if let Some(path) = explicit_private {
            store.load_private_file(path)?;
            store.private_path = Some(path.to_path_buf());
        } else if let Some(path) = priv_path {
            if path.exists() {
                store.load_private_file(&path)?;
                store.private_path = Some(path);
            }
        }

        Ok(store)
    }

    pub fn load_public_file(&mut self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path).map_err(|source| JbHttpError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let root: IndexMap<String, Value> = serde_json::from_str(&content)
            .map_err(|e| JbHttpError::Env(format!("Failed to parse {}: {e}", path.display())))?;

        for (env_name, env_val) in root {
            if env_name == "$schema" {
                continue;
            }
            if let Some(obj) = env_val.as_object() {
                let mut vars = IndexMap::new();
                for (k, v) in obj {
                    if k == "SSLConfiguration" {
                        continue;
                    }
                    if k == "Security" {
                        let auths = parse_security_auth(v);
                        if !auths.is_empty() {
                            self.public_auth.insert(env_name.clone(), auths);
                        }
                        continue;
                    }
                    vars.insert(k.clone(), json_value_to_string(v));
                }
                self.public_envs.insert(env_name, vars);
            }
        }
        Ok(())
    }

    pub fn load_private_file(&mut self, path: &Path) -> Result<()> {
        let content = std::fs::read_to_string(path).map_err(|source| JbHttpError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        let root: IndexMap<String, Value> = serde_json::from_str(&content)
            .map_err(|e| JbHttpError::Env(format!("Failed to parse {}: {e}", path.display())))?;

        for (env_name, env_val) in root {
            if env_name == "$schema" {
                continue;
            }
            if let Some(obj) = env_val.as_object() {
                let mut vars = IndexMap::new();
                for (k, v) in obj {
                    if k == "SSLConfiguration" {
                        if let Some(ssl) = parse_ssl_config(v) {
                            self.ssl_configs.insert(env_name.clone(), ssl);
                        }
                        continue;
                    }
                    if k == "Security" {
                        let auths = parse_security_auth(v);
                        if !auths.is_empty() {
                            self.private_auth.insert(env_name.clone(), auths);
                        }
                        continue;
                    }
                    vars.insert(k.clone(), json_value_to_string(v));
                }
                self.private_envs.insert(env_name, vars);
            }
        }
        Ok(())
    }

    /// Return all unique environment names defined across public and private files
    /// (excluding the special `$shared` section).
    pub fn env_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for k in self.public_envs.keys() {
            if k != "$shared" && !names.contains(k) {
                names.push(k.clone());
            }
        }
        for k in self.private_envs.keys() {
            if k != "$shared" && !names.contains(k) {
                names.push(k.clone());
            }
        }
        names
    }

    /// Get public variables for the selected environment (inheriting from `$shared`).
    pub fn public_vars(&self, env_name: Option<&str>) -> IndexMap<String, String> {
        let mut vars = self.public_envs.get("$shared").cloned().unwrap_or_default();
        if let Some(name) = env_name {
            if let Some(env_vars) = self.public_envs.get(name) {
                for (k, v) in env_vars {
                    vars.insert(k.clone(), v.clone());
                }
            }
        }
        vars
    }

    /// Get private variables for the selected environment (inheriting from `$shared`).
    pub fn private_vars(&self, env_name: Option<&str>) -> IndexMap<String, String> {
        let mut vars = self
            .private_envs
            .get("$shared")
            .cloned()
            .unwrap_or_default();
        if let Some(name) = env_name {
            if let Some(env_vars) = self.private_envs.get(name) {
                for (k, v) in env_vars {
                    vars.insert(k.clone(), v.clone());
                }
            }
        }
        vars
    }

    /// Get merged variables (private overrides public, both inheriting `$shared`).
    pub fn merged_vars(&self, env_name: Option<&str>) -> IndexMap<String, String> {
        let mut merged = self.public_vars(env_name);
        for (k, v) in self.private_vars(env_name) {
            merged.insert(k, v);
        }
        merged
    }

    /// Get non-empty secret values from the private env file (including `Security.Auth` secrets)
    /// for log/history/preview redaction.
    pub fn private_secret_values(&self, env_name: Option<&str>) -> Vec<String> {
        let mut secrets: Vec<String> = self
            .private_vars(env_name)
            .into_values()
            .filter(|v| !v.is_empty())
            .collect();

        // Include private Security.Auth client_secret / password values
        let scopes: Vec<&str> = match env_name {
            Some(n) => vec!["$shared", n],
            None => vec!["$shared"],
        };
        for scope in scopes {
            if let Some(auths) = self.private_auth.get(scope) {
                for cfg in auths.values() {
                    if let Some(s) = &cfg.client_secret {
                        if !s.is_empty() {
                            secrets.push(s.clone());
                        }
                    }
                    if let Some(p) = &cfg.password {
                        if !p.is_empty() {
                            secrets.push(p.clone());
                        }
                    }
                }
            }
        }

        // Sort longest-first so redaction replaces longer secrets before shorter substrings
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        secrets.dedup();
        secrets
    }

    /// Resolve merged `Security.Auth.<auth_id>` config across `$shared` and `env_name`,
    /// with private env fields overriding public env fields.
    pub fn auth_config(&self, env_name: Option<&str>, auth_id: &str) -> Option<AuthConfig> {
        let mut layers: Vec<&AuthConfig> = Vec::new();
        if let Some(c) = self.public_auth.get("$shared").and_then(|m| m.get(auth_id)) {
            layers.push(c);
        }
        if let Some(name) = env_name {
            if let Some(c) = self.public_auth.get(name).and_then(|m| m.get(auth_id)) {
                layers.push(c);
            }
        }
        if let Some(c) = self.private_auth.get("$shared").and_then(|m| m.get(auth_id)) {
            layers.push(c);
        }
        if let Some(name) = env_name {
            if let Some(c) = self.private_auth.get(name).and_then(|m| m.get(auth_id)) {
                layers.push(c);
            }
        }

        if layers.is_empty() {
            return None;
        }

        let mut merged = AuthConfig::default();
        for layer in layers {
            if !layer.auth_type.is_empty() {
                merged.auth_type = layer.auth_type.clone();
            }
            if layer.token_url.is_some() {
                merged.token_url = layer.token_url.clone();
            }
            if layer.client_id.is_some() {
                merged.client_id = layer.client_id.clone();
            }
            if layer.client_secret.is_some() {
                merged.client_secret = layer.client_secret.clone();
            }
            if layer.username.is_some() {
                merged.username = layer.username.clone();
            }
            if layer.password.is_some() {
                merged.password = layer.password.clone();
            }
            if layer.scope.is_some() {
                merged.scope = layer.scope.clone();
            }
            if layer.grant_type != OAuth2GrantType::ClientCredentials {
                merged.grant_type = layer.grant_type;
            }
            if layer.credentials_in_basic_header {
                merged.credentials_in_basic_header = true;
            }
        }
        if merged.auth_type.is_empty() {
            merged.auth_type = "OAuth2".to_string();
        }
        Some(merged)
    }

    /// Directory containing `http-client.private.env.json` (used for relative SSL cert paths).
    pub fn private_base_dir(&self) -> Option<&Path> {
        self.private_path.as_deref().and_then(|p| p.parent())
    }

    /// Get SSL configuration for the selected environment (falling back to `$shared`).
    pub fn ssl_config(&self, env_name: Option<&str>) -> SslConfig {
        env_name
            .and_then(|n| self.ssl_configs.get(n))
            .or_else(|| self.ssl_configs.get("$shared"))
            .cloned()
            .unwrap_or_default()
    }
}

fn find_upwards(start_dir: &Path, filename: &str) -> Option<PathBuf> {
    let mut cur = if start_dir.is_file() {
        start_dir.parent()?.to_path_buf()
    } else {
        start_dir.to_path_buf()
    };

    for _ in 0..8 {
        let candidate = cur.join(filename);
        if candidate.is_file() {
            return Some(candidate);
        }
        if !cur.pop() {
            break;
        }
    }
    None
}

fn json_value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn parse_ssl_config(v: &Value) -> Option<SslConfig> {
    let obj = v.as_object()?;
    let mut cfg = SslConfig::default();

    if let Some(verify) = obj.get("verifyHostCertificate").and_then(|v| v.as_bool()) {
        cfg.verify_host_certificate = verify;
    }
    if let Some(cert) = obj.get("clientCertificate") {
        cfg.client_certificate = parse_cert_spec(cert);
    }
    if let Some(key) = obj.get("clientCertificateKey") {
        cfg.client_certificate_key = parse_cert_spec(key);
    }
    if let Some(has_pass) = obj
        .get("hasCertificatePassphrase")
        .and_then(|v| v.as_bool())
    {
        cfg.has_certificate_passphrase = has_pass;
    }
    if let Some(pass) = obj.get("certificatePassphrase").and_then(|v| v.as_str()) {
        cfg.passphrase = Some(pass.to_string());
    }

    Some(cfg)
}

fn parse_cert_spec(v: &Value) -> Option<CertSpec> {
    match v {
        Value::String(s) => Some(CertSpec {
            path: s.clone(),
            format: None,
        }),
        Value::Object(map) => {
            let path = map.get("path")?.as_str()?.to_string();
            let format = map
                .get("format")
                .and_then(|f| f.as_str())
                .map(|s| s.to_string());
            Some(CertSpec { path, format })
        }
        _ => None,
    }
}

fn parse_security_auth(v: &Value) -> IndexMap<String, AuthConfig> {
    let mut out = IndexMap::new();
    let Some(auth_obj) = v.get("Auth").and_then(|a| a.as_object()) else {
        return out;
    };

    for (auth_id, entry) in auth_obj {
        let Some(map) = entry.as_object() else {
            continue;
        };
        let get_str = |keys: &[&str]| -> Option<String> {
            for k in keys {
                if let Some(s) = map.get(*k).and_then(|val| val.as_str()) {
                    return Some(s.to_string());
                }
            }
            None
        };

        let auth_type = get_str(&["Type", "type"]).unwrap_or_default();
        let grant_raw = get_str(&["Grant Type", "grantType", "grant_type"]).unwrap_or_default();
        let grant_type = if grant_raw.eq_ignore_ascii_case("password") {
            OAuth2GrantType::Password
        } else {
            OAuth2GrantType::ClientCredentials
        };
        let creds_mode = get_str(&["Client Credentials", "clientCredentials"]).unwrap_or_default();
        let credentials_in_basic_header = creds_mode.eq_ignore_ascii_case("basic");

        out.insert(
            auth_id.clone(),
            AuthConfig {
                auth_type,
                grant_type,
                token_url: get_str(&["Token URL", "tokenUrl", "token_url"]),
                client_id: get_str(&["Client ID", "clientId", "client_id"]),
                client_secret: get_str(&["Client Secret", "clientSecret", "client_secret"]),
                username: get_str(&["Username", "username"]),
                password: get_str(&["Password", "password"]),
                scope: get_str(&["Scope", "scope"]),
                credentials_in_basic_header,
            },
        );
    }

    out
}
