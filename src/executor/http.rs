use crate::cookies::CookieJar;
use crate::env::SslConfig;
use crate::error::{JbHttpError, Result};
use crate::model::{
    Directives, Header, HttpResponse, HttpVersion, MultipartBody, RequestBody, ResolvedRequest,
};
use crate::variables::VariableContext;
use base64::Engine;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{ClientBuilder, Identity, Method};
use std::path::Path;
use std::time::{Duration, Instant};
use url::Url;

pub struct HttpExecConfig<'a> {
    pub base_dir: &'a Path,
    pub ssl_base_dir: &'a Path,
    pub directives: &'a Directives,
    pub ssl: &'a SslConfig,
    pub insecure_override: bool,
    pub default_timeout: Duration,
    pub default_connect_timeout: Duration,
    pub use_cookies: bool,
}

pub async fn execute_http(
    resolved: &ResolvedRequest,
    vars: &VariableContext,
    cookies: &mut CookieJar,
    cfg: &HttpExecConfig<'_>,
) -> Result<HttpResponse> {
    let mut builder = ClientBuilder::new();

    if cfg.directives.no_redirect {
        builder = builder.redirect(Policy::none());
    } else {
        builder = builder.redirect(Policy::limited(10));
    }

    let timeout = cfg.directives.timeout.unwrap_or(cfg.default_timeout);
    let connect_timeout = cfg
        .directives
        .connection_timeout
        .unwrap_or(cfg.default_connect_timeout);
    builder = builder.timeout(timeout).connect_timeout(connect_timeout);

    if cfg.insecure_override || !cfg.ssl.verify_host_certificate {
        builder = builder.danger_accept_invalid_certs(true);
    }

    if let Some(http_ver) = resolved.http_version {
        match http_ver {
            HttpVersion::Http11 => {
                builder = builder.http1_only();
            }
            HttpVersion::Http2PriorKnowledge => {
                builder = builder.http2_prior_knowledge();
            }
            HttpVersion::Http2 => {}
        }
    }

    // Optional client certificate (PEM, DER, or passphrase-encrypted PKCS#8 PEM)
    if let Some(cert_spec) = &cfg.ssl.client_certificate {
        let pem_bytes = load_client_identity_pem(cfg.ssl_base_dir, cfg.ssl, cert_spec)?;
        let identity = Identity::from_pem(&pem_bytes)
            .map_err(|e| JbHttpError::Http(format!("Failed to load client certificate: {e}")))?;
        builder = builder.identity(identity);
    }

    let client = builder
        .build()
        .map_err(|e| JbHttpError::Http(format!("Failed to build HTTP client: {e}")))?;

    let method = Method::from_bytes(resolved.method.as_bytes())
        .map_err(|e| JbHttpError::Http(format!("Invalid HTTP method '{}': {e}", resolved.method)))?;

    let parsed_url = Url::parse(&resolved.url)
        .map_err(|e| JbHttpError::Http(format!("Invalid URL '{}': {e}", resolved.url)))?;

    let mut req_headers = HeaderMap::new();
    let mut has_manual_cookie = false;
    let is_multipart = matches!(resolved.body, RequestBody::Multipart { .. });

    for h in &resolved.headers {
        // When building multipart with reqwest, let reqwest set the Content-Type with boundary
        // unless we construct raw multipart bytes ourselves (we build raw multipart bytes so
        // the exact boundary from the .http file is preserved!).
        let _ = is_multipart;

        let name = HeaderName::from_bytes(h.name.as_bytes())
            .map_err(|e| JbHttpError::Http(format!("Invalid header name '{}': {e}", h.name)))?;

        let effective_value = normalize_auth_header(&h.name, &h.value);
        if h.name.eq_ignore_ascii_case("cookie") {
            has_manual_cookie = true;
        }
        let val = HeaderValue::from_str(&effective_value).map_err(|e| {
            JbHttpError::Http(format!(
                "Invalid header value for '{}': {e}",
                h.name
            ))
        })?;
        req_headers.append(name, val);
    }

    // Attach cookies from cookie jar if enabled and no explicit Cookie header overrides
    if cfg.use_cookies && !cfg.directives.no_cookie_jar && !has_manual_cookie {
        if let Some(cookie_hdr) = cookies.cookie_header_for(&parsed_url) {
            if let Ok(val) = HeaderValue::from_str(&cookie_hdr) {
                req_headers.insert(reqwest::header::COOKIE, val);
            }
        }
    }

    let mut req_builder = client.request(method, parsed_url.clone()).headers(req_headers);

    match &resolved.body {
        RequestBody::Empty => {}
        RequestBody::Text(text) => {
            req_builder = req_builder.body(text.clone());
        }
        RequestBody::File {
            path,
            substitute_vars,
        } => {
            let full_path = resolve_rel_path(cfg.base_dir, path);
            if *substitute_vars {
                let raw = std::fs::read_to_string(&full_path).map_err(|source| JbHttpError::Io {
                    path: full_path,
                    source,
                })?;
                req_builder = req_builder.body(vars.interpolate(&raw));
            } else {
                let bytes = std::fs::read(&full_path).map_err(|source| JbHttpError::Io {
                    path: full_path,
                    source,
                })?;
                req_builder = req_builder.body(bytes);
            }
        }
        RequestBody::Multipart { boundary, parts } => {
            let raw_body = build_raw_multipart(boundary, parts, cfg.base_dir, vars)?;
            req_builder = req_builder.body(raw_body);
        }
        RequestBody::GraphQl { .. } | RequestBody::WebSocket(_) => {}
    }

    let started = Instant::now();
    let resp = req_builder
        .send()
        .await
        .map_err(|e| JbHttpError::Http(e.to_string()))?;

    let status = resp.status();
    let version = format!("{:?}", resp.version());

    let mut resp_headers = Vec::new();
    let mut set_cookies = Vec::new();
    let mut content_type: Option<String> = None;
    let mut charset: Option<String> = None;

    for (k, v) in resp.headers() {
        let name = k.as_str().to_string();
        let value = v.to_str().unwrap_or("").to_string();
        if name.eq_ignore_ascii_case("set-cookie") {
            set_cookies.push(value.clone());
        }
        if name.eq_ignore_ascii_case("content-type") && content_type.is_none() {
            let (mime, cs) = parse_content_type(&value);
            content_type = Some(mime);
            charset = cs;
        }
        resp_headers.push(Header { name, value });
    }

    let body_bytes = resp
        .bytes()
        .await
        .map_err(|e| JbHttpError::Http(format!("Failed to read response body: {e}")))?
        .to_vec();
    let duration_ms = started.elapsed().as_millis();

    if cfg.use_cookies && !cfg.directives.no_cookie_jar && !set_cookies.is_empty() {
        cookies.store_from_set_cookie(&parsed_url, &set_cookies);
    }

    let body = String::from_utf8_lossy(&body_bytes).into_owned();

    Ok(HttpResponse {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or("").to_string(),
        version,
        headers: resp_headers,
        body,
        body_bytes,
        content_type,
        charset,
        duration_ms,
        ws_messages: Vec::new(),
    })
}

/// JetBrains allows `Authorization: Basic username password` (space-separated) and auto-encodes it.
pub fn normalize_auth_header(name: &str, value: &str) -> String {
    if !name.eq_ignore_ascii_case("authorization") {
        return value.to_string();
    }
    let trimmed = value.trim();
    if let Some(rest) = trimmed
        .strip_prefix("Basic ")
        .or_else(|| trimmed.strip_prefix("basic "))
    {
        let rest = rest.trim();
        // If there's whitespace separating username and password, encode as base64("user:pass")
        if let Some((user, pass)) = rest.split_once(char::is_whitespace) {
            let creds = format!("{}:{}", user.trim(), pass.trim());
            let encoded = base64::engine::general_purpose::STANDARD.encode(creds.as_bytes());
            return format!("Basic {encoded}");
        }
        // If it contains ':' (e.g. `Basic user:pass`), encode it as well
        if rest.contains(':') {
            let encoded = base64::engine::general_purpose::STANDARD.encode(rest.as_bytes());
            return format!("Basic {encoded}");
        }
    }
    value.to_string()
}

fn build_raw_multipart(
    boundary: &str,
    parts: &[crate::model::MultipartPart],
    base_dir: &Path,
    vars: &VariableContext,
) -> Result<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    for part in parts {
        buf.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        for h in &part.headers {
            buf.extend_from_slice(format!("{}: {}\r\n", h.name, h.value).as_bytes());
        }
        buf.extend_from_slice(b"\r\n");
        match &part.body {
            MultipartBody::Text(t) => {
                buf.extend_from_slice(t.as_bytes());
            }
            MultipartBody::File {
                path,
                substitute_vars,
            } => {
                let full_path = resolve_rel_path(base_dir, path);
                if *substitute_vars {
                    let s =
                        std::fs::read_to_string(&full_path).map_err(|source| JbHttpError::Io {
                            path: full_path,
                            source,
                        })?;
                    buf.extend_from_slice(vars.interpolate(&s).as_bytes());
                } else {
                    let bytes = std::fs::read(&full_path).map_err(|source| JbHttpError::Io {
                        path: full_path,
                        source,
                    })?;
                    buf.extend_from_slice(&bytes);
                }
            }
        }
        buf.extend_from_slice(b"\r\n");
    }
    buf.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok(buf)
}

fn parse_content_type(raw: &str) -> (String, Option<String>) {
    let mut parts = raw.split(';');
    let mime = parts.next().unwrap_or("").trim().to_string();
    let mut charset = None;
    for param in parts {
        let p = param.trim();
        if let Some(cs) = p
            .strip_prefix("charset=")
            .or_else(|| p.strip_prefix("CHARSET="))
        {
            charset = Some(cs.trim_matches('"').to_string());
        }
    }
    (mime, charset)
}

fn resolve_rel_path(base_dir: &Path, path_str: &str) -> std::path::PathBuf {
    let p = Path::new(path_str);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

/// Load client certificate + optional private key into a unified PEM buffer suitable for rustls.
/// Supports PEM, DER (`format: "DER"` or `.der`/`.cer`), and passphrase-encrypted PKCS#8 PEM keys.
pub fn load_client_identity_pem(
    ssl_base_dir: &Path,
    ssl: &SslConfig,
    cert_spec: &crate::env::CertSpec,
) -> Result<Vec<u8>> {
    let cert_path = resolve_rel_path(ssl_base_dir, &cert_spec.path);
    let fmt = cert_spec
        .format
        .as_deref()
        .map(|s| s.to_ascii_uppercase())
        .or_else(|| {
            cert_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_uppercase())
        })
        .unwrap_or_else(|| "PEM".to_string());

    if fmt == "P12" || fmt == "PFX" || fmt == "PKCS12" {
        return Err(JbHttpError::Http(format!(
            "PKCS#12 client certificate '{}' is not supported by the rustls backend; convert to PEM with `openssl pkcs12 -in {} -out client.pem -nodes`",
            cert_path.display(),
            cert_path.display()
        )));
    }

    let raw_cert = std::fs::read(&cert_path).map_err(|source| JbHttpError::Io {
        path: cert_path.clone(),
        source,
    })?;

    let mut pem_out = if fmt == "DER" || fmt == "CER" || !raw_cert.starts_with(b"-----") {
        der_to_pem(&raw_cert, "CERTIFICATE").into_bytes()
    } else {
        raw_cert
    };

    if let Some(key_spec) = &ssl.client_certificate_key {
        let key_path = resolve_rel_path(ssl_base_dir, &key_spec.path);
        let key_fmt = key_spec
            .format
            .as_deref()
            .map(|s| s.to_ascii_uppercase())
            .or_else(|| {
                key_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_uppercase())
            })
            .unwrap_or_else(|| "PEM".to_string());

        let raw_key = std::fs::read(&key_path).map_err(|source| JbHttpError::Io {
            path: key_path.clone(),
            source,
        })?;

        let key_pem = if key_fmt == "DER" || !raw_key.starts_with(b"-----") {
            der_to_pem(&raw_key, "PRIVATE KEY").into_bytes()
        } else {
            let key_str = String::from_utf8_lossy(&raw_key);
            if key_str.contains("BEGIN ENCRYPTED PRIVATE KEY") {
                decrypt_pkcs8_pem(&key_str, ssl)?
            } else {
                raw_key
            }
        };

        pem_out.push(b'\n');
        pem_out.extend_from_slice(&key_pem);
    } else {
        // Check if combined cert+key PEM file contains an encrypted private key
        let combined = String::from_utf8_lossy(&pem_out);
        if combined.contains("BEGIN ENCRYPTED PRIVATE KEY") {
            let decrypted = decrypt_pkcs8_pem(&combined, ssl)?;
            pem_out.push(b'\n');
            pem_out.extend_from_slice(&decrypted);
        }
    }

    Ok(pem_out)
}

fn decrypt_pkcs8_pem(pem_str: &str, ssl: &SslConfig) -> Result<Vec<u8>> {
    use pkcs8::DecodePrivateKey;

    let passphrase = ssl
        .passphrase
        .clone()
        .or_else(|| std::env::var("JBHTTP_CERT_PASSPHRASE").ok())
        .ok_or_else(|| {
            JbHttpError::Http(
                "Encrypted client private key requires a passphrase: set JBHTTP_CERT_PASSPHRASE or certificatePassphrase in http-client.private.env.json"
                    .to_string(),
            )
        })?;

    // Extract the ENCRYPTED PRIVATE KEY PEM block if combined with certificates
    let block = extract_pem_block(pem_str, "ENCRYPTED PRIVATE KEY").unwrap_or(pem_str);
    let secret_doc = pkcs8::SecretDocument::from_pkcs8_encrypted_pem(block, &passphrase)
        .map_err(|e| JbHttpError::Http(format!("Failed to decrypt PKCS#8 private key: {e}")))?;
    let plain_pem = secret_doc
        .to_pem("PRIVATE KEY", pkcs8::LineEnding::LF)
        .map_err(|e| JbHttpError::Http(format!("Failed to encode decrypted private key: {e}")))?;
    Ok(plain_pem.as_bytes().to_vec())
}

fn extract_pem_block<'a>(input: &'a str, label: &str) -> Option<&'a str> {
    let start_marker = format!("-----BEGIN {label}-----");
    let end_marker = format!("-----END {label}-----");
    let start = input.find(&start_marker)?;
    let end_rel = input[start..].find(&end_marker)?;
    Some(&input[start..start + end_rel + end_marker.len()])
}

fn der_to_pem(der: &[u8], label: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}
