use crate::error::{JbHttpError, Result};
use crate::model::{Header, RequestBody, ResolvedRequest};
use base64::Engine;

/// Convert a cURL command string into JetBrains `.http` syntax.
pub fn curl_to_http(curl_cmd: &str) -> Result<String> {
    // Handle shell line continuations `\` + newline
    let cleaned = curl_cmd.replace("\\\r\n", " ").replace("\\\n", " ");
    let tokens = shell_words::split(&cleaned)
        .map_err(|e| JbHttpError::Curl(format!("Failed to tokenize curl command: {e}")))?;

    if tokens.is_empty() {
        return Err(JbHttpError::Curl("Empty curl command".to_string()));
    }

    let mut idx = 0usize;
    if tokens[0] == "curl" {
        idx = 1;
    }

    let mut method: Option<String> = None;
    let mut url: Option<String> = None;
    let mut headers: Vec<Header> = Vec::new();
    let mut data_parts: Vec<String> = Vec::new();
    let mut form_parts: Vec<String> = Vec::new();
    let mut follow_redirects = false;
    let mut is_head = false;
    let mut is_get_with_data = false;

    while idx < tokens.len() {
        let tok = &tokens[idx];
        match tok.as_str() {
            "-X" | "--request" => {
                idx += 1;
                if let Some(m) = tokens.get(idx) {
                    method = Some(m.to_ascii_uppercase());
                }
            }
            "-H" | "--header" => {
                idx += 1;
                if let Some(h) = tokens.get(idx) {
                    if let Some((k, v)) = h.split_once(':') {
                        headers.push(Header {
                            name: k.trim().to_string(),
                            value: v.trim().to_string(),
                        });
                    }
                }
            }
            "-u" | "--user" => {
                idx += 1;
                if let Some(creds) = tokens.get(idx) {
                    let encoded = base64::engine::general_purpose::STANDARD.encode(creds.as_bytes());
                    headers.push(Header {
                        name: "Authorization".to_string(),
                        value: format!("Basic {encoded}"),
                    });
                }
            }
            "-A" | "--user-agent" => {
                idx += 1;
                if let Some(ua) = tokens.get(idx) {
                    headers.push(Header {
                        name: "User-Agent".to_string(),
                        value: ua.clone(),
                    });
                }
            }
            "-b" | "--cookie" => {
                idx += 1;
                if let Some(c) = tokens.get(idx) {
                    headers.push(Header {
                        name: "Cookie".to_string(),
                        value: c.clone(),
                    });
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" | "--data-ascii"
            | "--data-urlencode" => {
                idx += 1;
                if let Some(d) = tokens.get(idx) {
                    data_parts.push(d.clone());
                }
            }
            "-F" | "--form" => {
                idx += 1;
                if let Some(f) = tokens.get(idx) {
                    form_parts.push(f.clone());
                }
            }
            "-L" | "--location" => {
                follow_redirects = true;
            }
            "-I" | "--head" => {
                is_head = true;
            }
            "-G" | "--get" => {
                is_get_with_data = true;
            }
            "--url" => {
                idx += 1;
                if let Some(u) = tokens.get(idx) {
                    url = Some(u.clone());
                }
            }
            "-k" | "--insecure" | "-s" | "--silent" | "-S" | "--show-error" | "-v"
            | "--verbose" | "-i" | "--include" | "--compressed" | "--http2" | "--http1.1" => {
                // Boolean flags without argument
            }
            "-o" | "--output" | "-m" | "--max-time" | "--connect-timeout" | "-x" | "--proxy"
            | "--cacert" | "--cert" | "--key" => {
                // Flags taking one argument we don't directly map to body/url
                idx += 1;
            }
            other if other.starts_with('-') => {
                // Ignore unknown flags gracefully
            }
            positional => {
                if url.is_none() {
                    url = Some(positional.to_string());
                }
            }
        }
        idx += 1;
    }

    let mut target_url =
        url.ok_or_else(|| JbHttpError::Curl("No URL found in curl command".to_string()))?;

    let final_method = if let Some(m) = method {
        m
    } else if is_head {
        "HEAD".to_string()
    } else if is_get_with_data {
        "GET".to_string()
    } else if !data_parts.is_empty() || !form_parts.is_empty() {
        "POST".to_string()
    } else {
        "GET".to_string()
    };

    if is_get_with_data && !data_parts.is_empty() {
        let sep = if target_url.contains('?') { '&' } else { '?' };
        target_url.push(sep);
        target_url.push_str(&data_parts.join("&"));
        data_parts.clear();
    }

    let mut out = String::new();
    if !follow_redirects {
        // Note: curl does not follow redirects by default unless -L is set
    }
    out.push_str(&format!("{final_method} {target_url}\n"));

    let has_content_type = headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("content-type"));

    if !form_parts.is_empty() {
        let boundary = "WebAppBoundary";
        if !has_content_type {
            headers.push(Header {
                name: "Content-Type".to_string(),
                value: format!("multipart/form-data; boundary={boundary}"),
            });
        }
        for h in &headers {
            out.push_str(&format!("{}: {}\n", h.name, h.value));
        }
        out.push('\n');
        for fp in &form_parts {
            if let Some((k, v)) = fp.split_once('=') {
                out.push_str(&format!("--{boundary}\n"));
                if let Some(file_path) = v.strip_prefix('@') {
                    let filename = std::path::Path::new(file_path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "file".to_string());
                    out.push_str(&format!(
                        "Content-Disposition: form-data; name=\"{k}\"; filename=\"{filename}\"\n\n< {file_path}\n"
                    ));
                } else {
                    out.push_str(&format!(
                        "Content-Disposition: form-data; name=\"{k}\"\n\n{v}\n"
                    ));
                }
            }
        }
        out.push_str(&format!("--{boundary}--\n"));
        return Ok(out);
    }

    if !data_parts.is_empty() && !has_content_type {
        let combined = data_parts.join("&");
        let trimmed = combined.trim();
        let ct = if trimmed.starts_with('{') || trimmed.starts_with('[') {
            "application/json"
        } else {
            "application/x-www-form-urlencoded"
        };
        headers.push(Header {
            name: "Content-Type".to_string(),
            value: ct.to_string(),
        });
    }

    for h in &headers {
        out.push_str(&format!("{}: {}\n", h.name, h.value));
    }

    if !data_parts.is_empty() {
        out.push('\n');
        if data_parts.len() == 1 {
            if let Some(file_path) = data_parts[0].strip_prefix('@') {
                out.push_str(&format!("< {file_path}\n"));
            } else {
                out.push_str(&data_parts[0]);
                out.push('\n');
            }
        } else {
            out.push_str(&data_parts.join("&"));
            out.push('\n');
        }
    }

    Ok(out)
}

/// Convert a resolved request into an equivalent `curl` command.
pub fn request_to_curl(req: &ResolvedRequest) -> String {
    let mut parts: Vec<String> = vec!["curl".to_string()];

    if req.method != "GET" {
        parts.push("-X".to_string());
        let m = if req.method == "GRAPHQL" {
            "POST"
        } else {
            req.method.as_str()
        };
        parts.push(m.to_string());
    }

    parts.push(shell_quote(&req.url));

    for h in &req.headers {
        parts.push("-H".to_string());
        parts.push(shell_quote(&format!("{}: {}", h.name, h.value)));
    }

    match &req.body {
        RequestBody::Empty => {}
        RequestBody::Text(text) => {
            if !text.is_empty() {
                parts.push("-d".to_string());
                parts.push(shell_quote(text));
            }
        }
        RequestBody::File { path, .. } => {
            parts.push("--data-binary".to_string());
            parts.push(shell_quote(&format!("@{path}")));
        }
        RequestBody::GraphQl { query, variables } => {
            let mut payload = serde_json::json!({ "query": query });
            if let Some(vars) = variables {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(vars) {
                    payload["variables"] = v;
                }
            }
            if !req
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("content-type"))
            {
                parts.push("-H".to_string());
                parts.push(shell_quote("Content-Type: application/json"));
            }
            parts.push("-d".to_string());
            parts.push(shell_quote(&payload.to_string()));
        }
        RequestBody::Multipart {
            parts: mp_parts, ..
        } => {
            for p in mp_parts {
                let name = p
                    .headers
                    .iter()
                    .find(|h| h.name.eq_ignore_ascii_case("content-disposition"))
                    .and_then(|h| extract_disposition_field(&h.value, "name"))
                    .unwrap_or_else(|| "field".to_string());
                let val = match &p.body {
                    crate::model::MultipartBody::Text(t) => format!("{name}={}", t.trim()),
                    crate::model::MultipartBody::File { path, .. } => format!("{name}=@{path}"),
                };
                parts.push("-F".to_string());
                parts.push(shell_quote(&val));
            }
        }
        RequestBody::WebSocket(_) => {}
    }

    parts.join(" \\\n  ")
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn extract_disposition_field(header_val: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = header_val.find(&needle)? + needle.len();
    let end = header_val[start..].find('"')?;
    Some(header_val[start..start + end].to_string())
}
