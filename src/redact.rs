use crate::model::{
    ExecutionOutcome, Header, MultipartBody, MultipartPart, RequestBody, ResolvedRequest, WsAction,
};
use base64::Engine;
use std::path::Path;

pub const REDACTED: &str = "***REDACTED***";

/// Replace every non-empty secret string in `text` with `***REDACTED***`.
pub fn redact_str(text: &str, secrets: &[String]) -> String {
    if secrets.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let mut out = text.to_string();
    for secret in secrets {
        if !secret.is_empty() && out.contains(secret.as_str()) {
            out = out.replace(secret.as_str(), REDACTED);
        }
    }
    out
}

/// Redact a header value, also catching Base64-encoded Basic auth credentials containing a secret.
pub fn redact_header_value(name: &str, value: &str, secrets: &[String]) -> String {
    let redacted = redact_str(value, secrets);
    if !name.eq_ignore_ascii_case("authorization") || secrets.is_empty() {
        return redacted;
    }

    if let Some(rest) = redacted
        .strip_prefix("Basic ")
        .or_else(|| redacted.strip_prefix("basic "))
    {
        if let Ok(decoded) =
            base64::engine::general_purpose::STANDARD.decode(rest.trim().as_bytes())
        {
            let decoded_str = String::from_utf8_lossy(&decoded);
            if secrets
                .iter()
                .any(|s| !s.is_empty() && decoded_str.contains(s.as_str()))
            {
                return format!("Basic {REDACTED}");
            }
        }
    }
    redacted
}

/// Return a copy of `ResolvedRequest` with all known secrets masked.
pub fn redact_resolved_request(req: &ResolvedRequest, secrets: &[String]) -> ResolvedRequest {
    if secrets.is_empty() {
        return req.clone();
    }
    let url = redact_str(&req.url, secrets);
    let headers = req
        .headers
        .iter()
        .map(|h| Header {
            name: h.name.clone(),
            value: redact_header_value(&h.name, &h.value, secrets),
        })
        .collect();

    let body = match &req.body {
        RequestBody::Empty => RequestBody::Empty,
        RequestBody::Text(t) => RequestBody::Text(redact_str(t, secrets)),
        RequestBody::File {
            path,
            substitute_vars,
        } => RequestBody::File {
            path: redact_str(path, secrets),
            substitute_vars: *substitute_vars,
        },
        RequestBody::Multipart { boundary, parts } => RequestBody::Multipart {
            boundary: boundary.clone(),
            parts: parts
                .iter()
                .map(|p| MultipartPart {
                    headers: p
                        .headers
                        .iter()
                        .map(|h| Header {
                            name: h.name.clone(),
                            value: redact_header_value(&h.name, &h.value, secrets),
                        })
                        .collect(),
                    body: match &p.body {
                        MultipartBody::Text(t) => MultipartBody::Text(redact_str(t, secrets)),
                        MultipartBody::File {
                            path,
                            substitute_vars,
                        } => MultipartBody::File {
                            path: redact_str(path, secrets),
                            substitute_vars: *substitute_vars,
                        },
                    },
                })
                .collect(),
        },
        RequestBody::GraphQl { query, variables } => RequestBody::GraphQl {
            query: redact_str(query, secrets),
            variables: variables.as_ref().map(|v| redact_str(v, secrets)),
        },
        RequestBody::WebSocket(actions) => RequestBody::WebSocket(
            actions
                .iter()
                .map(|a| match a {
                    WsAction::Send(m) => WsAction::Send(redact_str(m, secrets)),
                    WsAction::WaitForServer => WsAction::WaitForServer,
                })
                .collect(),
        ),
    };

    ResolvedRequest {
        protocol: req.protocol,
        method: req.method.clone(),
        url,
        http_version: req.http_version,
        headers,
        body,
    }
}

/// Return a redacted copy of an [`ExecutionOutcome`] suitable for JSON reports or verbose logs.
pub fn redact_outcome(outcome: &ExecutionOutcome, secrets: &[String]) -> ExecutionOutcome {
    if secrets.is_empty() {
        return outcome.clone();
    }
    let mut copy = outcome.clone();
    copy.resolved = redact_resolved_request(&copy.resolved, secrets);
    copy.logs = copy
        .logs
        .iter()
        .map(|l| redact_str(l, secrets))
        .collect();
    copy
}

/// Restrict file permissions to owner read/write (`0600`) on Unix platforms.
pub fn set_owner_only_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}
