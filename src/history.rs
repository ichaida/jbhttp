use crate::error::{JbHttpError, Result};
use crate::model::{Header, HttpResponse, OutputRedirect, RequestBody, ResolvedRequest};
use crate::redact::{redact_header_value, redact_str, set_owner_only_permissions};
use chrono::Utc;
use std::path::{Path, PathBuf};

const MAX_HISTORY_ENTRIES: usize = 50;

/// Append an executed request to `.idea/httpRequests/http-requests-log.http` (retaining last 50).
/// Any values listed in `secrets_to_redact` (e.g. from `http-client.private.env.json` or OAuth2
/// tokens) are masked before being written to disk, and file permissions are restricted to `0600`.
pub fn append_request_history(
    project_root: &Path,
    resolved: &ResolvedRequest,
    response: Option<&HttpResponse>,
    secrets_to_redact: &[String],
) -> Result<PathBuf> {
    let dir = project_root.join(".idea").join("httpRequests");
    std::fs::create_dir_all(&dir).map_err(|source| JbHttpError::Io {
        path: dir.clone(),
        source,
    })?;
    let log_path = dir.join("http-requests-log.http");

    let mut entries = if let Ok(existing) = std::fs::read_to_string(&log_path) {
        split_log_entries(&existing)
    } else {
        Vec::new()
    };

    let mut block = String::new();
    let ts = Utc::now().format("%Y-%m-%dT%H:%M:%S");
    let status_note = response
        .map(|r| format!("{} {}", r.status, r.status_text))
        .unwrap_or_else(|| "ERROR".to_string());
    block.push_str(&format!("### {ts} ({status_note})\n"));
    block.push_str(&format!(
        "{} {}\n",
        resolved.method,
        redact_str(&resolved.url, secrets_to_redact)
    ));
    for Header { name, value } in &resolved.headers {
        let safe_val = redact_header_value(name, value, secrets_to_redact);
        block.push_str(&format!("{name}: {safe_val}\n"));
    }
    if let RequestBody::Text(body) = &resolved.body {
        if !body.is_empty() {
            block.push('\n');
            block.push_str(&redact_str(body, secrets_to_redact));
            block.push('\n');
        }
    }

    entries.push(block);
    if entries.len() > MAX_HISTORY_ENTRIES {
        let excess = entries.len() - MAX_HISTORY_ENTRIES;
        entries.drain(0..excess);
    }

    let content = entries.join("\n");
    std::fs::write(&log_path, content).map_err(|source| JbHttpError::Io {
        path: log_path.clone(),
        source,
    })?;
    set_owner_only_permissions(&log_path);

    Ok(log_path)
}

fn split_log_entries(text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut current = String::new();
    for line in text.lines() {
        if line.starts_with("###") && !current.trim().is_empty() {
            entries.push(std::mem::take(&mut current));
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        entries.push(current);
    }
    entries
}

/// Save a response body to the file specified by `>>` or `>>!`.
/// For `>>` (`overwrite = false`), appends `-1`, `-2`, ... before the extension if the file exists.
pub fn write_output_redirect(
    redirect: &OutputRedirect,
    resolved_path_str: &str,
    base_dir: &Path,
    body_bytes: &[u8],
) -> Result<PathBuf> {
    let raw_path = Path::new(resolved_path_str);
    let initial = if raw_path.is_absolute() {
        raw_path.to_path_buf()
    } else {
        base_dir.join(raw_path)
    };

    let target = if redirect.overwrite || !initial.exists() {
        initial
    } else {
        next_available_path(&initial)
    };

    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|source| JbHttpError::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    std::fs::write(&target, body_bytes).map_err(|source| JbHttpError::Io {
        path: target.clone(),
        source,
    })?;

    Ok(target)
}

fn next_available_path(base: &Path) -> PathBuf {
    let parent = base.parent().unwrap_or_else(|| Path::new("."));
    let stem = base
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "response".to_string());
    let ext = base.extension().map(|e| e.to_string_lossy().into_owned());

    for n in 1..10_000 {
        let filename = match &ext {
            Some(e) => format!("{stem}-{n}.{e}"),
            None => format!("{stem}-{n}"),
        };
        let candidate = parent.join(filename);
        if !candidate.exists() {
            return candidate;
        }
    }
    base.to_path_buf()
}
