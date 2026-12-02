use crate::error::{JbHttpError, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use url::Url;

const MAX_COOKIES: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CookieEntry {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,
    /// RFC 2822 / HTTP date or `"-1"` (never expires, JetBrains convention)
    pub expires: Option<i64>,
}

/// JetBrains-compatible cookie jar persisted to `.idea/httpRequests/http-client.cookies`.
#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    pub path: Option<PathBuf>,
    pub entries: Vec<CookieEntry>,
}

impl CookieJar {
    pub fn default_path(project_root: &Path) -> PathBuf {
        project_root
            .join(".idea")
            .join("httpRequests")
            .join("http-client.cookies")
    }

    pub fn load_or_new(path: PathBuf) -> Self {
        let mut jar = Self {
            path: Some(path.clone()),
            entries: Vec::new(),
        };
        if let Ok(content) = std::fs::read_to_string(&path) {
            jar.parse_from_str(&content);
        }
        jar
    }

    pub fn parse_from_str(&mut self, content: &str) {
        self.entries.clear();
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() >= 4 {
                let domain = cols[0].trim().to_string();
                let path = cols[1].trim().to_string();
                let name = cols[2].trim().to_string();
                let value = cols[3].trim().to_string();
                let expires = cols.get(4).and_then(|raw| parse_expiry_col(raw.trim()));
                if !domain.is_empty() && !name.is_empty() {
                    self.entries.push(CookieEntry {
                        domain,
                        path: if path.is_empty() {
                            "/".to_string()
                        } else {
                            path
                        },
                        name,
                        value,
                        expires,
                    });
                }
            }
        }
        self.prune_expired_and_cap();
    }

    pub fn save(&self) -> Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| JbHttpError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
        let mut out = String::from("# domain\tpath\tname\tvalue\texpires\n");
        for c in &self.entries {
            let exp_str = match c.expires {
                None => "-1".to_string(),
                Some(ts) => DateTime::from_timestamp(ts, 0)
                    .map(|dt| dt.to_rfc2822())
                    .unwrap_or_else(|| "-1".to_string()),
            };
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                c.domain, c.path, c.name, c.value, exp_str
            ));
        }
        std::fs::write(path, out).map_err(|source| JbHttpError::Io {
            path: path.clone(),
            source,
        })?;
        crate::redact::set_owner_only_permissions(path);
        Ok(())
    }

    /// Build a `Cookie` header value for all non-expired cookies matching `url`.
    pub fn cookie_header_for(&self, url: &Url) -> Option<String> {
        let host = url.host_str()?.to_ascii_lowercase();
        let req_path = url.path();
        let now = Utc::now().timestamp();

        let pairs: Vec<String> = self
            .entries
            .iter()
            .filter(|c| {
                let not_expired = c.expires.map(|exp| exp > now).unwrap_or(true);
                not_expired && domain_matches(&host, &c.domain) && path_matches(req_path, &c.path)
            })
            .map(|c| format!("{}={}", c.name, c.value))
            .collect();

        if pairs.is_empty() {
            None
        } else {
            Some(pairs.join("; "))
        }
    }

    /// Ingest `Set-Cookie` header values returned from `url`.
    pub fn store_from_set_cookie(&mut self, url: &Url, set_cookie_headers: &[String]) {
        let Some(default_host) = url.host_str() else {
            return;
        };
        let default_path = default_cookie_path(url.path());

        for header_val in set_cookie_headers {
            let mut parts = header_val.split(';');
            let Some(kv) = parts.next() else { continue };
            let Some((name, value)) = kv.split_once('=') else {
                continue;
            };
            let name = name.trim().to_string();
            let value = value.trim().to_string();
            if name.is_empty() {
                continue;
            }

            let mut domain = default_host.to_ascii_lowercase();
            let mut path = default_path.clone();
            let mut expires: Option<i64> = None;
            let mut deleted = false;

            for attr in parts {
                let attr = attr.trim();
                if let Some((ak, av)) = attr.split_once('=') {
                    let ak_lower = ak.trim().to_ascii_lowercase();
                    let av = av.trim();
                    match ak_lower.as_str() {
                        "domain" => {
                            let d = av.trim_start_matches('.').to_ascii_lowercase();
                            if !d.is_empty() {
                                domain = d;
                            }
                        }
                        "path" if !av.is_empty() => {
                            path = av.to_string();
                        }
                        "max-age" => {
                            if let Ok(secs) = av.parse::<i64>() {
                                if secs <= 0 {
                                    deleted = true;
                                } else {
                                    expires = Some(Utc::now().timestamp() + secs);
                                }
                            }
                        }
                        "expires" => {
                            if let Some(ts) = parse_expiry_col(av) {
                                if ts <= Utc::now().timestamp() {
                                    deleted = true;
                                } else {
                                    expires = Some(ts);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }

            self.entries
                .retain(|c| !(c.domain == domain && c.path == path && c.name == name));

            if !deleted {
                self.entries.push(CookieEntry {
                    domain,
                    path,
                    name,
                    value,
                    expires,
                });
            }
        }

        self.prune_expired_and_cap();
    }

    fn prune_expired_and_cap(&mut self) {
        let now = Utc::now().timestamp();
        self.entries
            .retain(|c| c.expires.map(|exp| exp > now).unwrap_or(true));
        if self.entries.len() > MAX_COOKIES {
            let excess = self.entries.len() - MAX_COOKIES;
            self.entries.drain(0..excess);
        }
    }
}

fn parse_expiry_col(raw: &str) -> Option<i64> {
    if raw.is_empty() || raw == "-1" {
        return None;
    }
    if let Ok(ts) = raw.parse::<i64>() {
        return if ts < 0 { None } else { Some(ts) };
    }
    DateTime::parse_from_rfc2822(raw)
        .or_else(|_| DateTime::parse_from_rfc3339(raw))
        .ok()
        .map(|dt| dt.timestamp())
}

fn domain_matches(host: &str, cookie_domain: &str) -> bool {
    let cd = cookie_domain.trim_start_matches('.').to_ascii_lowercase();
    host == cd || host.ends_with(&format!(".{cd}"))
}

fn path_matches(req_path: &str, cookie_path: &str) -> bool {
    if cookie_path == "/" {
        return true;
    }
    req_path == cookie_path
        || req_path.starts_with(&format!("{}/", cookie_path.trim_end_matches('/')))
}

fn default_cookie_path(req_path: &str) -> String {
    if !req_path.starts_with('/') {
        return "/".to_string();
    }
    match req_path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => req_path[..idx].to_string(),
    }
}
