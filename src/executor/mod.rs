pub mod graphql;
pub mod http;
pub mod websocket;

use crate::auth::{find_auth_placeholders, AuthTokenKind, AuthTokenManager};
use crate::cookies::CookieJar;
use crate::env::EnvStore;
use crate::error::{JbHttpError, Result};
use crate::history::{append_request_history, write_output_redirect};
use crate::model::*;
use crate::parser::parse_file;
use crate::script::run_scripts;
use crate::variables::VariableContext;
use indexmap::IndexMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ExecutionOptions {
    pub env_name: Option<String>,
    pub cli_vars: IndexMap<String, String>,
    pub insecure: bool,
    pub default_timeout: Duration,
    pub default_connect_timeout: Duration,
    pub use_cookies: bool,
    pub save_history: bool,
    pub dry_run: bool,
    pub project_root: PathBuf,
}

impl Default for ExecutionOptions {
    fn default() -> Self {
        Self {
            env_name: None,
            cli_vars: IndexMap::new(),
            insecure: false,
            default_timeout: Duration::from_secs(60),
            default_connect_timeout: Duration::from_secs(15),
            use_cookies: true,
            save_history: true,
            dry_run: false,
            project_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        }
    }
}

/// Stateful execution session that persists `client.global`, cookies, OAuth2 tokens, and environment across requests.
#[derive(Debug, Clone)]
pub struct ExecutionSession {
    pub options: ExecutionOptions,
    pub env_store: EnvStore,
    pub global_vars: IndexMap<String, String>,
    pub cookies: CookieJar,
    pub auth_manager: AuthTokenManager,
}

impl ExecutionSession {
    pub fn new(options: ExecutionOptions, env_store: EnvStore) -> Self {
        let cookie_path = CookieJar::default_path(&options.project_root);
        let cookies = if options.use_cookies {
            CookieJar::load_or_new(cookie_path)
        } else {
            CookieJar::default()
        };
        Self {
            options,
            env_store,
            global_vars: IndexMap::new(),
            cookies,
            auth_manager: AuthTokenManager::default(),
        }
    }

    /// Return all known sensitive values (private env vars, Security.Auth secrets, and cached OAuth tokens)
    /// sorted longest-first for safe redaction.
    pub fn all_secrets(&self) -> Vec<String> {
        let mut secrets = self
            .env_store
            .private_secret_values(self.options.env_name.as_deref());
        secrets.extend(self.auth_manager.active_token_secrets());
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        secrets.dedup();
        secrets
    }

    /// Build a [`VariableContext`] for resolving a given request (used both by execution and TUI preview).
    pub fn build_variable_context(
        &self,
        file: &HttpFile,
        req: &HttpRequest,
        request_vars: &IndexMap<String, String>,
        run_overrides: &IndexMap<String, String>,
    ) -> VariableContext {
        let env_name = self.options.env_name.as_deref();
        let mut ctx = VariableContext::new(self.options.project_root.clone());
        ctx.public_env = self.env_store.public_vars(env_name);
        ctx.private_env = self.env_store.private_vars(env_name);
        ctx.file_vars = file.variables.clone();
        ctx.local_vars = req.local_variables.clone();
        ctx.cli_vars = self.options.cli_vars.clone();
        ctx.global_vars = self.global_vars.clone();
        ctx.request_vars = request_vars.clone();
        ctx.run_overrides = run_overrides.clone();
        ctx
    }

    /// Interpolate a request without executing it (ideal for `--dry-run`, `to-curl`, and TUI Resolved Preview).
    pub fn resolve_request(
        &self,
        file: &HttpFile,
        req: &HttpRequest,
        request_vars: &IndexMap<String, String>,
        run_overrides: &IndexMap<String, String>,
    ) -> ResolvedRequest {
        let vars = self.build_variable_context(file, req, request_vars, run_overrides);
        interpolate_request(req, &vars)
    }

    /// Execute all items (or a filtered subset) in an [`HttpFile`].
    pub async fn execute_file(
        &mut self,
        file: &HttpFile,
        filter_name: Option<&str>,
        filter_index: Option<usize>,
    ) -> Result<Vec<ExecutionOutcome>> {
        self.execute_file_inner(file, filter_name, filter_index, &IndexMap::new(), 0)
            .await
    }

    fn execute_file_inner<'a>(
        &'a mut self,
        file: &'a HttpFile,
        filter_name: Option<&'a str>,
        filter_index: Option<usize>,
        run_overrides: &'a IndexMap<String, String>,
        depth: usize,
    ) -> Pin<Box<dyn Future<Output = Result<Vec<ExecutionOutcome>>> + Send + 'a>> {
        Box::pin(async move {
            if depth > 16 {
                return Err(JbHttpError::Http(
                    "Exceeded maximum `run` recursion depth (16)".to_string(),
                ));
            }

            let base_dir = file
                .path
                .as_deref()
                .and_then(|p| p.parent())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| self.options.project_root.clone());

            let mut outcomes = Vec::new();

            for item in &file.items {
                match item {
                    FileItem::Request(req) => {
                        if let Some(name) = filter_name {
                            if !req.name.eq_ignore_ascii_case(name) {
                                continue;
                            }
                        }
                        if let Some(idx) = filter_index {
                            if req.index != idx {
                                continue;
                            }
                        }

                        match self.execute_request(file, req, run_overrides).await {
                            Ok(outcome) => outcomes.push(outcome),
                            Err(JbHttpError::Aborted) => break,
                            Err(e) => return Err(e),
                        }
                    }
                    FileItem::Run(run_dir) => {
                        // Skip run directives if user filtered to a specific request name/index
                        if filter_name.is_some() || filter_index.is_some() {
                            continue;
                        }
                        let mut merged_overrides = IndexMap::new();
                        // Propagate caller file's @var declarations to invoked files/requests
                        for (k, v) in &file.variables {
                            merged_overrides.insert(k.clone(), v.clone());
                        }
                        for (k, v) in run_overrides {
                            merged_overrides.insert(k.clone(), v.clone());
                        }
                        for (k, v) in &run_dir.overrides {
                            merged_overrides.insert(k.clone(), v.clone());
                        }

                        match &run_dir.target {
                            RunTarget::File(rel) => {
                                let target_path = resolve_path(&base_dir, rel);
                                let target_file = parse_file(&target_path)?;
                                let sub = self
                                    .execute_file_inner(
                                        &target_file,
                                        None,
                                        None,
                                        &merged_overrides,
                                        depth + 1,
                                    )
                                    .await?;
                                outcomes.extend(sub);
                            }
                            RunTarget::NamedRequest(req_name) => {
                                // Search current file first, then imported files
                                if let Some(found) = file
                                    .requests()
                                    .into_iter()
                                    .find(|r| r.name.eq_ignore_ascii_case(req_name))
                                {
                                    let outcome =
                                        self.execute_request(file, found, &merged_overrides).await?;
                                    outcomes.push(outcome);
                                } else {
                                    let mut executed = false;
                                    for imp in &file.imports {
                                        let imp_path = resolve_path(&base_dir, imp);
                                        let imp_file = parse_file(&imp_path)?;
                                        if let Some(found) = imp_file
                                            .requests()
                                            .into_iter()
                                            .find(|r| r.name.eq_ignore_ascii_case(req_name))
                                        {
                                            let outcome = self
                                                .execute_request(
                                                    &imp_file,
                                                    found,
                                                    &merged_overrides,
                                                )
                                                .await?;
                                            outcomes.push(outcome);
                                            executed = true;
                                            break;
                                        }
                                    }
                                    if !executed {
                                        return Err(JbHttpError::RequestNotFound(format!(
                                            "run #{req_name}"
                                        )));
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if self.options.use_cookies {
                let _ = self.cookies.save();
            }

            Ok(outcomes)
        })
    }

    /// Execute a single [`HttpRequest`] with pre-scripts, variable resolution, transport, cookies,
    /// output redirects, history, and response handler scripts.
    pub async fn execute_request(
        &mut self,
        file: &HttpFile,
        req: &HttpRequest,
        run_overrides: &IndexMap<String, String>,
    ) -> Result<ExecutionOutcome> {
        let base_dir = file
            .path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.options.project_root.clone());

        let mut request_vars: IndexMap<String, String> = IndexMap::new();
        let mut all_tests: Vec<TestResult> = Vec::new();
        let mut all_logs: Vec<String> = Vec::new();

        // Initial resolution before pre-request scripts
        let initial_resolved = self.resolve_request(file, req, &request_vars, run_overrides);
        let merged_env = self.env_store.merged_vars(self.options.env_name.as_deref());
        let raw_body_str = raw_body_preview(&req.body);

        // 1. Pre-request scripts
        if !req.pre_scripts.is_empty() {
            let pre_out = run_scripts(
                "pre-request",
                &file.file_scripts,
                &req.pre_scripts,
                &base_dir,
                &self.global_vars,
                &request_vars,
                &merged_env,
                &req.url,
                &raw_body_str,
                &initial_resolved,
                None,
            )?;
            self.global_vars = pre_out.global_vars;
            request_vars = pre_out.request_vars;
            all_tests.extend(pre_out.tests);
            all_logs.extend(pre_out.logs);
            if pre_out.aborted {
                return Err(JbHttpError::Aborted);
            }
        }

        // 2. Resolve any `{{$auth.token("id")}}` / `{{$auth.idToken("id")}}` placeholders (unless dry-run)
        if !self.options.dry_run {
            let auth_placeholders = collect_request_auth_placeholders(req);
            if !auth_placeholders.is_empty() {
                let env_name = self.options.env_name.clone();
                let scope = env_name.as_deref().unwrap_or("$default").to_string();
                let ssl = self.env_store.ssl_config(env_name.as_deref());
                let insecure = self.options.insecure || !ssl.verify_host_certificate;

                for ph in auth_placeholders {
                    let Some(auth_cfg) = self
                        .env_store
                        .auth_config(env_name.as_deref(), &ph.auth_id)
                    else {
                        return Ok(ExecutionOutcome {
                            request_name: req.name.clone(),
                            request_index: req.index,
                            resolved: initial_resolved,
                            response: None,
                            tests: all_tests,
                            logs: all_logs,
                            saved_output_path: None,
                            error: Some(format!(
                                "Security.Auth configuration '{}' not found in environment",
                                ph.auth_id
                            )),
                        });
                    };

                    match self
                        .auth_manager
                        .get_token(&scope, &ph.auth_id, &auth_cfg, insecure)
                        .await
                    {
                        Ok(cached) => {
                            let val = match ph.kind {
                                AuthTokenKind::AccessToken => cached.access_token,
                                AuthTokenKind::IdToken => cached.id_token.unwrap_or_default(),
                            };
                            request_vars.insert(ph.key, val);
                        }
                        Err(e) => {
                            return Ok(ExecutionOutcome {
                                request_name: req.name.clone(),
                                request_index: req.index,
                                resolved: initial_resolved,
                                response: None,
                                tests: all_tests,
                                logs: all_logs,
                                saved_output_path: None,
                                error: Some(e.to_string()),
                            });
                        }
                    }
                }
            }
        }

        // 3. Final variable resolution (now including request.variables, client.global, and $auth tokens)
        let vars = self.build_variable_context(file, req, &request_vars, run_overrides);
        let resolved = interpolate_request(req, &vars);

        if self.options.dry_run {
            return Ok(ExecutionOutcome {
                request_name: req.name.clone(),
                request_index: req.index,
                resolved,
                response: None,
                tests: all_tests,
                logs: all_logs,
                saved_output_path: None,
                error: None,
            });
        }

        // 4. Dispatch according to protocol
        let ssl = self.env_store.ssl_config(self.options.env_name.as_deref());
        let ssl_base_dir = self
            .env_store
            .private_base_dir()
            .unwrap_or(&base_dir)
            .to_path_buf();
        let private_secrets = self.all_secrets();
        let http_cfg = http::HttpExecConfig {
            base_dir: &base_dir,
            ssl_base_dir: &ssl_base_dir,
            directives: &req.directives,
            ssl: &ssl,
            insecure_override: self.options.insecure,
            default_timeout: self.options.default_timeout,
            default_connect_timeout: self.options.default_connect_timeout,
            use_cookies: self.options.use_cookies,
        };

        let resp_result = match resolved.protocol {
            Protocol::Http => {
                http::execute_http(&resolved, &vars, &mut self.cookies, &http_cfg).await
            }
            Protocol::GraphQl => {
                graphql::execute_graphql(&resolved, &vars, &mut self.cookies, &http_cfg).await
            }
            Protocol::WebSocket => {
                let ws_timeout = req
                    .directives
                    .timeout
                    .unwrap_or(self.options.default_timeout);
                websocket::execute_websocket(&resolved, ws_timeout).await
            }
        };

        let response = match resp_result {
            Ok(r) => r,
            Err(e) => {
                if self.options.save_history && !req.directives.no_log {
                    let _ = append_request_history(
                        &self.options.project_root,
                        &resolved,
                        None,
                        &private_secrets,
                    );
                }
                return Ok(ExecutionOutcome {
                    request_name: req.name.clone(),
                    request_index: req.index,
                    resolved,
                    response: None,
                    tests: all_tests,
                    logs: all_logs,
                    saved_output_path: None,
                    error: Some(e.to_string()),
                });
            }
        };

        // 4. Save history (redacting secrets from http-client.private.env.json)
        if self.options.save_history && !req.directives.no_log {
            let _ = append_request_history(
                &self.options.project_root,
                &resolved,
                Some(&response),
                &private_secrets,
            );
        }

        // 5. Persist cookies immediately so callers/TUI see updates
        if self.options.use_cookies && !req.directives.no_cookie_jar {
            let _ = self.cookies.save();
        }

        // 6. Output redirection (>> or >>!)
        let mut saved_output_path = None;
        if let Some(redirect) = &req.output_redirect {
            let target_str = vars.interpolate(&redirect.path);
            let saved = write_output_redirect(
                redirect,
                &target_str,
                &base_dir,
                &response.body_bytes,
            )?;
            saved_output_path = Some(saved);
        }

        // 7. Response handler scripts
        if !req.response_handlers.is_empty() {
            let post_out = run_scripts(
                "response-handler",
                &file.file_scripts,
                &req.response_handlers,
                &base_dir,
                &self.global_vars,
                &request_vars,
                &merged_env,
                &req.url,
                &raw_body_str,
                &resolved,
                Some(&response),
            );
            match post_out {
                Ok(out) => {
                    self.global_vars = out.global_vars;
                    all_tests.extend(out.tests);
                    all_logs.extend(out.logs);
                    if out.aborted {
                        return Err(JbHttpError::Aborted);
                    }
                }
                Err(e) => {
                    return Ok(ExecutionOutcome {
                        request_name: req.name.clone(),
                        request_index: req.index,
                        resolved,
                        response: Some(response),
                        tests: all_tests,
                        logs: all_logs,
                        saved_output_path,
                        error: Some(e.to_string()),
                    });
                }
            }
        }

        Ok(ExecutionOutcome {
            request_name: req.name.clone(),
            request_index: req.index,
            resolved,
            response: Some(response),
            tests: all_tests,
            logs: all_logs,
            saved_output_path,
            error: None,
        })
    }
}

fn interpolate_request(req: &HttpRequest, vars: &VariableContext) -> ResolvedRequest {
    let url = vars.interpolate(&req.url);
    let headers = req
        .headers
        .iter()
        .map(|h| Header {
            name: vars.interpolate(&h.name),
            value: vars.interpolate(&h.value),
        })
        .collect();

    let body = match &req.body {
        RequestBody::Empty => RequestBody::Empty,
        RequestBody::Text(t) => RequestBody::Text(vars.interpolate(t)),
        RequestBody::File {
            path,
            substitute_vars,
        } => RequestBody::File {
            path: vars.interpolate(path),
            substitute_vars: *substitute_vars,
        },
        RequestBody::Multipart { boundary, parts } => RequestBody::Multipart {
            boundary: vars.interpolate(boundary),
            parts: parts
                .iter()
                .map(|p| MultipartPart {
                    headers: p
                        .headers
                        .iter()
                        .map(|h| Header {
                            name: vars.interpolate(&h.name),
                            value: vars.interpolate(&h.value),
                        })
                        .collect(),
                    body: match &p.body {
                        MultipartBody::Text(t) => MultipartBody::Text(vars.interpolate(t)),
                        MultipartBody::File {
                            path,
                            substitute_vars,
                        } => MultipartBody::File {
                            path: vars.interpolate(path),
                            substitute_vars: *substitute_vars,
                        },
                    },
                })
                .collect(),
        },
        RequestBody::GraphQl { query, variables } => RequestBody::GraphQl {
            query: vars.interpolate(query),
            variables: variables.as_ref().map(|v| vars.interpolate(v)),
        },
        RequestBody::WebSocket(actions) => RequestBody::WebSocket(
            actions
                .iter()
                .map(|a| match a {
                    WsAction::Send(msg) => WsAction::Send(vars.interpolate(msg)),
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

fn raw_body_preview(body: &RequestBody) -> String {
    match body {
        RequestBody::Empty => String::new(),
        RequestBody::Text(t) => t.clone(),
        RequestBody::File { path, .. } => format!("< {path}"),
        RequestBody::GraphQl { query, .. } => query.clone(),
        RequestBody::Multipart { .. } => "[multipart]".to_string(),
        RequestBody::WebSocket(_) => "[websocket]".to_string(),
    }
}

fn resolve_path(base_dir: &Path, rel: &str) -> PathBuf {
    let p = Path::new(rel);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        base_dir.join(p)
    }
}

fn collect_request_auth_placeholders(req: &HttpRequest) -> Vec<crate::auth::AuthPlaceholder> {
    let mut found = find_auth_placeholders(&req.url);
    for h in &req.headers {
        found.extend(find_auth_placeholders(&h.value));
    }
    match &req.body {
        RequestBody::Text(t) => found.extend(find_auth_placeholders(t)),
        RequestBody::GraphQl { query, variables } => {
            found.extend(find_auth_placeholders(query));
            if let Some(v) = variables {
                found.extend(find_auth_placeholders(v));
            }
        }
        RequestBody::WebSocket(actions) => {
            for a in actions {
                if let WsAction::Send(m) = a {
                    found.extend(find_auth_placeholders(m));
                }
            }
        }
        _ => {}
    }
    let mut deduped = Vec::new();
    for ph in found {
        if !deduped
            .iter()
            .any(|existing: &crate::auth::AuthPlaceholder| existing.key == ph.key)
        {
            deduped.push(ph);
        }
    }
    deduped
}
