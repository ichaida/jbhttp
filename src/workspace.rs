use crate::model::{MultipartBody, RequestBody, ResolvedRequest, WsAction};
use std::path::{Path, PathBuf};

/// Recursively discover `.http` and `.rest` files up to depth 3, skipping build/VCS folders.
pub fn discover_http_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(root, 0, &mut files, |path| {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("http") || ext.eq_ignore_ascii_case("rest"))
            .unwrap_or(false)
    });
    files.sort();
    files
}

/// Recursively discover JetBrains environment files (`http-client.env.json`, `http-client.private.env.json`).
pub fn discover_env_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(root, 0, &mut files, |path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|name| {
                name == "http-client.env.json"
                    || name == "http-client.private.env.json"
                    || name.ends_with(".env.json")
            })
            .unwrap_or(false)
    });
    files.sort();
    files
}

fn collect_files<F>(dir: &Path, depth: usize, out: &mut Vec<PathBuf>, predicate: F)
where
    F: Fn(&Path) -> bool + Copy,
{
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if path.is_dir() {
            if matches!(
                name_str.as_ref(),
                "target" | ".git" | "node_modules" | ".idea" | "dist" | "build" | ".zcode"
            ) {
                continue;
            }
            collect_files(&path, depth + 1, out, predicate);
        } else if predicate(&path) {
            out.push(path);
        }
    }
}

pub fn display_rel(base: &Path, path: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// Format an interpolated [`ResolvedRequest`] back into readable `.http` preview syntax.
pub fn format_resolved_request(req: &ResolvedRequest) -> String {
    let mut out = format!("{} {}\n", req.method, req.url);
    for h in &req.headers {
        out.push_str(&format!("{}: {}\n", h.name, h.value));
    }
    match &req.body {
        RequestBody::Empty => {}
        RequestBody::Text(t) => {
            out.push('\n');
            out.push_str(t);
        }
        RequestBody::File {
            path,
            substitute_vars,
        } => {
            out.push_str(&format!(
                "\n{} {path}",
                if *substitute_vars { "<@" } else { "<" }
            ));
        }
        RequestBody::GraphQl { query, variables } => {
            out.push('\n');
            out.push_str(query);
            if let Some(v) = variables {
                out.push_str("\n\n");
                out.push_str(v);
            }
        }
        RequestBody::Multipart { boundary, parts } => {
            out.push('\n');
            for p in parts {
                out.push_str(&format!("--{boundary}\n"));
                for h in &p.headers {
                    out.push_str(&format!("{}: {}\n", h.name, h.value));
                }
                out.push('\n');
                match &p.body {
                    MultipartBody::Text(t) => out.push_str(t),
                    MultipartBody::File { path, .. } => {
                        out.push_str(&format!("< {path}"));
                    }
                }
                out.push('\n');
            }
            out.push_str(&format!("--{boundary}--"));
        }
        RequestBody::WebSocket(actions) => {
            out.push('\n');
            for a in actions {
                match a {
                    WsAction::Send(m) => {
                        out.push_str(m);
                        out.push_str("\n===\n");
                    }
                    WsAction::WaitForServer => {
                        out.push_str("=== wait-for-server\n");
                    }
                }
            }
        }
    }
    out
}
