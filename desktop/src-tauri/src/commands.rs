use crate::state::{DesktopState, ManagedState};
use chrono::Utc;
use indexmap::IndexMap;
use jbhttp::cookies::CookieEntry;
use jbhttp::curl::{curl_to_http, request_to_curl};
use jbhttp::model::{
    ExecutionOutcome, Header, HttpFile, HttpRequest, Protocol, RequestBody, TestResult,
    WsTranscriptEntry,
};
use jbhttp::redact::{redact_outcome, redact_resolved_request};
use jbhttp::workspace::{
    discover_env_files, discover_http_files, display_rel, format_resolved_request,
};
use jbhttp::{parse_str, ExecutionSession};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceFileEntry {
    pub path: String,
    pub relative_path: String,
    pub name: String,
    pub is_private_env: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub root: String,
    pub http_files: Vec<WorkspaceFileEntry>,
    pub env_files: Vec<WorkspaceFileEntry>,
    pub env_names: Vec<String>,
    pub active_env: Option<String>,
    pub has_private_env: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestDirectivesDto {
    pub no_redirect: bool,
    pub no_cookie_jar: bool,
    pub no_log: bool,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedRequestSummary {
    pub index: usize,
    pub name: String,
    pub line: usize,
    pub protocol: Protocol,
    pub method: String,
    pub url: String,
    pub has_pre_script: bool,
    pub has_response_handler: bool,
    pub directives: RequestDirectivesDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedFileDto {
    pub requests: Vec<ParsedRequestSummary>,
    pub variable_count: usize,
    pub imports: Vec<String>,
    pub parse_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResponseDto {
    pub status: u16,
    pub status_text: String,
    pub version: String,
    pub headers: Vec<Header>,
    pub body: String,
    pub body_size: usize,
    pub content_type: Option<String>,
    pub charset: Option<String>,
    pub duration_ms: u64,
    pub ws_messages: Vec<WsTranscriptEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionOutcomeDto {
    pub run_id: String,
    pub timestamp: String,
    pub file_path: String,
    pub request_name: String,
    pub request_index: usize,
    pub protocol: Protocol,
    pub method: String,
    pub url: String,
    pub resolved_headers: Vec<Header>,
    pub resolved_body: String,
    pub curl: String,
    pub response: Option<HttpResponseDto>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub saved_output_path: Option<String>,
    pub error: Option<String>,
    pub is_success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunProgressEvent {
    pub file_path: String,
    pub request_index: usize,
    pub request_name: String,
    pub stage: String,
    pub outcome: Option<ExecutionOutcomeDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableRowDto {
    pub name: String,
    pub value: String,
    pub source: String,
    pub is_secret: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInspectorDto {
    pub variables: Vec<VariableRowDto>,
    pub globals: Vec<(String, String)>,
    pub cookies: Vec<CookieEntry>,
    pub active_env: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedPreviewDto {
    pub formatted_http: String,
    pub curl: String,
    pub secrets_redacted: bool,
}

#[tauri::command]
pub async fn open_workspace(
    path: Option<String>,
    state: State<'_, ManagedState>,
) -> Result<WorkspaceInfo, String> {
    let mut guard = state.0.lock().await;
    if let Some(p) = path {
        let pb = PathBuf::from(p);
        if !pb.is_dir() {
            return Err(format!("'{}' is not an existing directory", pb.display()));
        }
        *guard = DesktopState::for_workspace(pb);
    } else {
        guard.reload_env();
    }
    Ok(build_workspace_info(&guard))
}

#[tauri::command]
pub async fn read_file(path: String, state: State<'_, ManagedState>) -> Result<String, String> {
    let root = { state.0.lock().await.workspace_root.clone() };
    let safe = ensure_inside_workspace(&root, Path::new(&path))?;
    std::fs::read_to_string(&safe).map_err(|e| format!("Failed to read {}: {e}", safe.display()))
}

#[tauri::command]
pub async fn write_file(
    path: String,
    content: String,
    state: State<'_, ManagedState>,
) -> Result<WorkspaceInfo, String> {
    let mut guard = state.0.lock().await;
    let safe = ensure_inside_workspace(&guard.workspace_root, Path::new(&path))?;
    if let Some(parent) = safe.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }
    std::fs::write(&safe, &content)
        .map_err(|e| format!("Failed to write {}: {e}", safe.display()))?;

    // If an environment file was edited, reload EnvStore automatically
    if safe
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.ends_with(".env.json"))
        .unwrap_or(false)
    {
        guard.reload_env();
    }

    Ok(build_workspace_info(&guard))
}

#[tauri::command]
pub async fn create_http_file(
    relative_name: String,
    state: State<'_, ManagedState>,
) -> Result<WorkspaceFileEntry, String> {
    let guard = state.0.lock().await;
    let trimmed = relative_name.trim();
    if trimmed.is_empty() {
        return Err("File name cannot be empty".to_string());
    }
    let with_ext = if trimmed.ends_with(".http") || trimmed.ends_with(".rest") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.http")
    };
    let target = guard.workspace_root.join(&with_ext);
    let safe = ensure_inside_workspace(&guard.workspace_root, &target)?;
    if safe.exists() {
        return Err(format!("File '{}' already exists", safe.display()));
    }
    if let Some(parent) = safe.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory: {e}"))?;
    }
    let template = "### New Request\n# @name sample-request\nGET https://httpbin.org/get\nAccept: application/json\n\n> {%\nclient.test(\"Status is 200\", () => {\n    client.assert(response.status === 200, \"Expected 200 OK\");\n});\n%}\n";
    std::fs::write(&safe, template)
        .map_err(|e| format!("Failed to create file {}: {e}", safe.display()))?;

    Ok(make_file_entry(&guard.workspace_root, &safe))
}

#[tauri::command]
pub async fn parse_http_content(content: String, path: Option<String>) -> ParsedFileDto {
    match parse_str(&content) {
        Ok(mut file) => {
            if let Some(p) = path {
                file.path = Some(PathBuf::from(p));
            }
            let requests = file.requests().into_iter().map(summarize_request).collect();
            ParsedFileDto {
                requests,
                variable_count: file.variables.len(),
                imports: file.imports,
                parse_error: None,
            }
        }
        Err(e) => ParsedFileDto {
            requests: Vec::new(),
            variable_count: 0,
            imports: Vec::new(),
            parse_error: Some(e.to_string()),
        },
    }
}

#[tauri::command]
pub async fn set_environment(
    env_name: Option<String>,
    state: State<'_, ManagedState>,
) -> Result<WorkspaceInfo, String> {
    let mut guard = state.0.lock().await;
    guard.session.options.env_name = env_name.filter(|s| !s.is_empty());
    Ok(build_workspace_info(&guard))
}

#[tauri::command]
pub async fn get_session_inspector(
    file_path: Option<String>,
    content: Option<String>,
    request_index: Option<usize>,
    show_secrets: bool,
    state: State<'_, ManagedState>,
) -> Result<SessionInspectorDto, String> {
    let guard = state.0.lock().await;
    Ok(build_inspector_dto(
        &guard.session,
        file_path.as_deref(),
        content.as_deref(),
        request_index,
        show_secrets,
    ))
}

#[tauri::command]
pub async fn preview_resolved(
    file_path: String,
    content: String,
    request_index: usize,
    show_secrets: bool,
    state: State<'_, ManagedState>,
) -> Result<ResolvedPreviewDto, String> {
    let guard = state.0.lock().await;
    let mut file = parse_str(&content).map_err(|e| e.to_string())?;
    file.path = Some(PathBuf::from(&file_path));

    let req = file
        .requests()
        .into_iter()
        .find(|r| r.index == request_index)
        .ok_or_else(|| format!("Request #{request_index} not found"))?;

    Ok(build_resolved_preview_dto(
        &guard.session,
        &file,
        req,
        show_secrets,
    ))
}

#[tauri::command]
pub async fn run_request(
    file_path: String,
    content: String,
    request_index: usize,
    show_secrets: bool,
    state: State<'_, ManagedState>,
) -> Result<ExecutionOutcomeDto, String> {
    let mut file = parse_str(&content).map_err(|e| e.to_string())?;
    file.path = Some(PathBuf::from(&file_path));

    let req = file
        .requests()
        .into_iter()
        .find(|r| r.index == request_index)
        .cloned()
        .ok_or_else(|| format!("Request #{request_index} not found"))?;

    // Clone session so the mutex isn't held while waiting on network I/O
    let mut session_clone = { state.0.lock().await.session.clone() };
    let outcome = session_clone
        .execute_request(&file, &req, &IndexMap::new())
        .await
        .map_err(|e| e.to_string())?;

    let secrets = if show_secrets {
        Vec::new()
    } else {
        session_clone.all_secrets()
    };

    // Merge updated session state back
    {
        let mut guard = state.0.lock().await;
        guard.session.global_vars = session_clone.global_vars;
        guard.session.cookies = session_clone.cookies;
        guard.session.auth_manager = session_clone.auth_manager;
    }

    Ok(outcome_to_dto(&file_path, &outcome, &secrets))
}

#[tauri::command]
pub async fn run_all_requests(
    app: AppHandle,
    file_path: String,
    content: String,
    show_secrets: bool,
    state: State<'_, ManagedState>,
) -> Result<Vec<ExecutionOutcomeDto>, String> {
    let mut file = parse_str(&content).map_err(|e| e.to_string())?;
    file.path = Some(PathBuf::from(&file_path));

    let mut session_clone = { state.0.lock().await.session.clone() };
    let requests: Vec<HttpRequest> = file.requests().into_iter().cloned().collect();
    let mut results = Vec::with_capacity(requests.len());

    for req in requests {
        let _ = app.emit(
            "jbhttp://run-progress",
            RunProgressEvent {
                file_path: file_path.clone(),
                request_index: req.index,
                request_name: req.name.clone(),
                stage: "started".to_string(),
                outcome: None,
            },
        );

        match session_clone
            .execute_request(&file, &req, &IndexMap::new())
            .await
        {
            Ok(outcome) => {
                let secrets = if show_secrets {
                    Vec::new()
                } else {
                    session_clone.all_secrets()
                };
                let dto = outcome_to_dto(&file_path, &outcome, &secrets);
                let _ = app.emit(
                    "jbhttp://run-progress",
                    RunProgressEvent {
                        file_path: file_path.clone(),
                        request_index: req.index,
                        request_name: req.name.clone(),
                        stage: "finished".to_string(),
                        outcome: Some(dto.clone()),
                    },
                );
                results.push(dto);
            }
            Err(jbhttp::JbHttpError::Aborted) => break,
            Err(e) => return Err(e.to_string()),
        }
    }

    {
        let mut guard = state.0.lock().await;
        guard.session.global_vars = session_clone.global_vars;
        guard.session.cookies = session_clone.cookies;
        guard.session.auth_manager = session_clone.auth_manager;
    }

    Ok(results)
}

#[tauri::command]
pub async fn convert_curl(curl_cmd: String) -> Result<String, String> {
    curl_to_http(&curl_cmd).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn clear_globals(state: State<'_, ManagedState>) -> Result<(), String> {
    let mut guard = state.0.lock().await;
    guard.session.global_vars.clear();
    Ok(())
}

#[tauri::command]
pub async fn clear_cookies(state: State<'_, ManagedState>) -> Result<(), String> {
    let mut guard = state.0.lock().await;
    guard.session.cookies.entries.clear();
    let _ = guard.session.cookies.save();
    Ok(())
}

// --- Pure helper functions (easily unit-tested without a live Tauri runtime) ---

fn build_workspace_info(state: &DesktopState) -> WorkspaceInfo {
    let root = &state.workspace_root;
    let http_files = discover_http_files(root)
        .into_iter()
        .map(|p| make_file_entry(root, &p))
        .collect();
    let env_files = discover_env_files(root)
        .into_iter()
        .map(|p| make_file_entry(root, &p))
        .collect();

    WorkspaceInfo {
        root: root.to_string_lossy().into_owned(),
        http_files,
        env_files,
        env_names: state.session.env_store.env_names(),
        active_env: state.session.options.env_name.clone(),
        has_private_env: state.session.env_store.private_path.is_some(),
    }
}

fn make_file_entry(root: &Path, path: &Path) -> WorkspaceFileEntry {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let is_private_env = name.contains(".private.env.json");
    WorkspaceFileEntry {
        path: path.to_string_lossy().into_owned(),
        relative_path: display_rel(root, path),
        name,
        is_private_env,
    }
}

fn summarize_request(req: &HttpRequest) -> ParsedRequestSummary {
    ParsedRequestSummary {
        index: req.index,
        name: req.name.clone(),
        line: req.line,
        protocol: req.protocol,
        method: req.method.clone(),
        url: req.url.clone(),
        has_pre_script: !req.pre_scripts.is_empty(),
        has_response_handler: !req.response_handlers.is_empty(),
        directives: RequestDirectivesDto {
            no_redirect: req.directives.no_redirect,
            no_cookie_jar: req.directives.no_cookie_jar,
            no_log: req.directives.no_log,
            timeout_ms: req.directives.timeout.map(|d| d.as_millis() as u64),
        },
    }
}

pub fn build_inspector_dto(
    session: &ExecutionSession,
    file_path: Option<&str>,
    content: Option<&str>,
    request_index: Option<usize>,
    show_secrets: bool,
) -> SessionInspectorDto {
    let snapshot = if let Some(text) = content {
        if let Ok(mut file) = parse_str(text) {
            if let Some(fp) = file_path {
                file.path = Some(PathBuf::from(fp));
            }
            let req = request_index
                .and_then(|idx| file.requests().into_iter().find(|r| r.index == idx))
                .or_else(|| file.requests().into_iter().next());
            if let Some(req) = req {
                session
                    .build_variable_context(&file, req, &IndexMap::new(), &IndexMap::new())
                    .snapshot()
            } else {
                env_only_snapshot(session)
            }
        } else {
            env_only_snapshot(session)
        }
    } else {
        env_only_snapshot(session)
    };

    let variables = snapshot
        .into_iter()
        .map(|(name, value, source)| {
            let is_secret = source == "private-env";
            let display_val = if is_secret && !show_secrets {
                "••••••••".to_string()
            } else {
                value
            };
            VariableRowDto {
                name,
                value: display_val,
                source: source.to_string(),
                is_secret,
            }
        })
        .collect();

    let globals = session
        .global_vars
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    SessionInspectorDto {
        variables,
        globals,
        cookies: session.cookies.entries.clone(),
        active_env: session.options.env_name.clone(),
    }
}

fn env_only_snapshot(session: &ExecutionSession) -> Vec<(String, String, &'static str)> {
    let mut ctx = jbhttp::VariableContext::new(session.options.project_root.clone());
    let env_name = session.options.env_name.as_deref();
    ctx.public_env = session.env_store.public_vars(env_name);
    ctx.private_env = session.env_store.private_vars(env_name);
    ctx.global_vars = session.global_vars.clone();
    ctx.snapshot()
}

pub fn build_resolved_preview_dto(
    session: &ExecutionSession,
    file: &HttpFile,
    req: &HttpRequest,
    show_secrets: bool,
) -> ResolvedPreviewDto {
    let raw_resolved = session.resolve_request(file, req, &IndexMap::new(), &IndexMap::new());
    let (effective, secrets_redacted) = if show_secrets {
        (raw_resolved, false)
    } else {
        let secrets = session.all_secrets();
        let redacted = redact_resolved_request(&raw_resolved, &secrets);
        let changed = format_resolved_request(&redacted) != format_resolved_request(&raw_resolved);
        (redacted, changed)
    };

    ResolvedPreviewDto {
        formatted_http: format_resolved_request(&effective),
        curl: request_to_curl(&effective),
        secrets_redacted,
    }
}

pub fn outcome_to_dto(
    file_path: &str,
    outcome: &ExecutionOutcome,
    secrets: &[String],
) -> ExecutionOutcomeDto {
    let safe = redact_outcome(outcome, secrets);
    let resolved_body = match &safe.resolved.body {
        RequestBody::Empty => String::new(),
        RequestBody::Text(t) => t.clone(),
        RequestBody::File {
            path,
            substitute_vars,
        } => format!("{} {path}", if *substitute_vars { "<@" } else { "<" }),
        RequestBody::GraphQl { query, variables } => match variables {
            Some(v) => format!("{query}\n\n{v}"),
            None => query.clone(),
        },
        RequestBody::Multipart { .. } => format_resolved_request(&safe.resolved),
        RequestBody::WebSocket(_) => format_resolved_request(&safe.resolved),
    };

    let response = safe.response.as_ref().map(|r| HttpResponseDto {
        status: r.status,
        status_text: r.status_text.clone(),
        version: r.version.clone(),
        headers: r.headers.clone(),
        body: r.body.clone(),
        body_size: r.body_bytes.len(),
        content_type: r.content_type.clone(),
        charset: r.charset.clone(),
        duration_ms: r.duration_ms as u64,
        ws_messages: r.ws_messages.clone(),
    });

    ExecutionOutcomeDto {
        run_id: Uuid::new_v4().to_string(),
        timestamp: Utc::now().format("%H:%M:%S").to_string(),
        file_path: file_path.to_string(),
        request_name: safe.request_name.clone(),
        request_index: safe.request_index,
        protocol: safe.resolved.protocol,
        method: safe.resolved.method.clone(),
        url: safe.resolved.url.clone(),
        resolved_headers: safe.resolved.headers.clone(),
        resolved_body,
        curl: request_to_curl(&safe.resolved),
        response,
        tests: safe.tests.clone(),
        logs: safe.logs.clone(),
        saved_output_path: safe
            .saved_output_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        error: safe.error.clone(),
        is_success: outcome.is_success(),
    }
}

/// Ensure `target` stays inside `workspace_root` (preventing path traversal outside opened folder).
pub fn ensure_inside_workspace(workspace_root: &Path, target: &Path) -> Result<PathBuf, String> {
    let canon_root = std::fs::canonicalize(workspace_root)
        .map_err(|e| format!("Invalid workspace root: {e}"))?;

    let full = if target.is_absolute() {
        target.to_path_buf()
    } else {
        canon_root.join(target)
    };

    let normalized = if full.exists() {
        std::fs::canonicalize(&full).map_err(|e| format!("Invalid path: {e}"))?
    } else {
        normalize_nonexistent(&full)?
    };

    if !normalized.starts_with(&canon_root) {
        return Err(format!(
            "Access denied: '{}' is outside the active workspace",
            target.display()
        ));
    }
    Ok(normalized)
}

fn normalize_nonexistent(path: &Path) -> Result<PathBuf, String> {
    let mut existing = path.to_path_buf();
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name() else {
            return Err(format!("Cannot resolve path '{}'", path.display()));
        };
        tail.push(name.to_os_string());
        if !existing.pop() {
            break;
        }
    }
    let mut base = std::fs::canonicalize(&existing)
        .map_err(|e| format!("Invalid parent directory: {e}"))?;
    for seg in tail.into_iter().rev() {
        for comp in Path::new(&seg).components() {
            match comp {
                Component::Normal(c) => base.push(c),
                Component::ParentDir => {
                    base.pop();
                }
                _ => {}
            }
        }
    }
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jbhttp::{EnvStore, ExecutionOptions};
    use tempfile::TempDir;

    #[test]
    fn workspace_path_guard_blocks_traversal() {
        let tmp = TempDir::new().unwrap();
        let inside = tmp.path().join("api.http");
        std::fs::write(&inside, "GET https://example.com").unwrap();
        assert!(ensure_inside_workspace(tmp.path(), &inside).is_ok());
        assert!(ensure_inside_workspace(tmp.path(), Path::new("/etc/passwd")).is_err());
        assert!(ensure_inside_workspace(tmp.path(), &tmp.path().join("../../outside.http")).is_err());
    }

    #[test]
    fn preview_and_inspector_mask_private_secrets_by_default() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(
            tmp.path().join("http-client.env.json"),
            r#"{"dev":{"host":"https://api.example.com"}}"#,
        )
        .unwrap();
        std::fs::write(
            tmp.path().join("http-client.private.env.json"),
            r#"{"dev":{"apiKey":"ultra-secret-token"}}"#,
        )
        .unwrap();

        let store = EnvStore::load(tmp.path(), None, None).unwrap();
        let opts = ExecutionOptions {
            env_name: Some("dev".into()),
            project_root: tmp.path().to_path_buf(),
            use_cookies: false,
            save_history: false,
            ..ExecutionOptions::default()
        };
        let session = ExecutionSession::new(opts, store);
        let src = "GET {{host}}/me\nX-Api-Key: {{apiKey}}\n";
        let file = parse_str(src).unwrap();
        let req = file.requests()[0];

        let masked = build_resolved_preview_dto(&session, &file, req, false);
        assert!(masked.secrets_redacted);
        assert!(!masked.formatted_http.contains("ultra-secret-token"));
        assert!(!masked.curl.contains("ultra-secret-token"));
        assert!(masked.formatted_http.contains("***REDACTED***"));

        let revealed = build_resolved_preview_dto(&session, &file, req, true);
        assert!(!revealed.secrets_redacted);
        assert!(revealed.formatted_http.contains("ultra-secret-token"));

        let inspector_masked = build_inspector_dto(&session, None, Some(src), Some(1), false);
        let key_row = inspector_masked
            .variables
            .iter()
            .find(|v| v.name == "apiKey")
            .unwrap();
        assert!(key_row.is_secret);
        assert_eq!(key_row.value, "••••••••");
    }
}
