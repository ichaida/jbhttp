use crate::curl::request_to_curl;
use crate::env::EnvStore;
use crate::error::Result;
use crate::executor::{ExecutionOptions, ExecutionSession};
use crate::model::{ExecutionOutcome, HttpFile, HttpRequest, RequestBody, ResolvedRequest};
use crate::parser::parse_file;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use indexmap::IndexMap;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
    Requests,
    RequestView,
    ResponseView,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestViewMode {
    Source,
    Resolved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseTab {
    Body,
    Headers,
    TestsAndLogs,
    Variables,
    Cookies,
}

impl ResponseTab {
    pub const ALL: [ResponseTab; 5] = [
        ResponseTab::Body,
        ResponseTab::Headers,
        ResponseTab::TestsAndLogs,
        ResponseTab::Variables,
        ResponseTab::Cookies,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ResponseTab::Body => "1:Body",
            ResponseTab::Headers => "2:Headers",
            ResponseTab::TestsAndLogs => "3:Tests & Logs",
            ResponseTab::Variables => "4:Variables",
            ResponseTab::Cookies => "5:Cookies",
        }
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let idx = Self::ALL.iter().position(|t| *t == self).unwrap_or(0);
        Self::ALL[(idx + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalState {
    None,
    EnvPicker { selected: usize },
    FilePicker { selected: usize },
    CurlPreview { scroll: u16 },
    Help,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppAction {
    None,
    Quit,
    RunSelected,
    RunAll,
    OpenEditor,
    ReloadFile,
}

pub struct AppState {
    pub workspace_dir: PathBuf,
    pub discovered_files: Vec<PathBuf>,
    pub active_file_path: Option<PathBuf>,
    pub explicit_env_file: Option<PathBuf>,
    pub explicit_private_env_file: Option<PathBuf>,
    pub http_file: HttpFile,
    pub session: ExecutionSession,

    pub focus: FocusPane,
    pub selected_request: usize,
    pub request_view_mode: RequestViewMode,
    pub response_tab: ResponseTab,
    pub request_scroll: u16,
    pub response_scroll: u16,
    pub reveal_secrets: bool,

    pub modal: ModalState,
    pub running: Option<String>,
    pub spinner_tick: usize,
    pub status_message: String,

    /// request.index -> latest ExecutionOutcome
    pub results: HashMap<usize, ExecutionOutcome>,
}

impl AppState {
    pub fn load(
        target: Option<PathBuf>,
        env_name: Option<String>,
        explicit_env_file: Option<&Path>,
        explicit_private_env_file: Option<&Path>,
        insecure: bool,
    ) -> Result<Self> {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let (workspace_dir, initial_file) = match target {
            Some(p) if p.is_file() => {
                let dir = p
                    .parent()
                    .map(|d| d.to_path_buf())
                    .filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or_else(|| cwd.clone());
                (dir, Some(p))
            }
            Some(p) if p.is_dir() => (p, None),
            Some(p) => (cwd.clone(), Some(p)),
            None => (cwd.clone(), None),
        };

        let mut discovered_files = discover_http_files(&workspace_dir);
        if let Some(ref f) = initial_file {
            if !discovered_files.contains(f) {
                discovered_files.insert(0, f.clone());
            }
        }

        let active_file_path = initial_file.or_else(|| discovered_files.first().cloned());

        let (http_file, status_message) = match &active_file_path {
            Some(path) => match parse_file(path) {
                Ok(f) => {
                    let count = f.requests().len();
                    (
                        f,
                        format!("Loaded {} ({count} requests)", display_rel(&workspace_dir, path)),
                    )
                }
                Err(e) => (HttpFile::default(), format!("Parse error: {e}")),
            },
            None => (
                HttpFile::default(),
                "No .http or .rest files found in workspace".to_string(),
            ),
        };

        let env_start = active_file_path
            .as_deref()
            .and_then(|p| p.parent())
            .unwrap_or(&workspace_dir);
        let env_store = if explicit_env_file.is_some() || explicit_private_env_file.is_some() {
            EnvStore::load(env_start, explicit_env_file, explicit_private_env_file)?
        } else {
            EnvStore::load(env_start, None, None).unwrap_or_default()
        };

        // Pick requested env, or auto-select the first env if available
        let selected_env = env_name.or_else(|| env_store.env_names().into_iter().next());

        let options = ExecutionOptions {
            env_name: selected_env,
            insecure,
            project_root: workspace_dir.clone(),
            ..ExecutionOptions::default()
        };
        let session = ExecutionSession::new(options, env_store);

        Ok(Self {
            workspace_dir,
            discovered_files,
            active_file_path,
            explicit_env_file: explicit_env_file.map(Path::to_path_buf),
            explicit_private_env_file: explicit_private_env_file.map(Path::to_path_buf),
            http_file,
            session,
            focus: FocusPane::Requests,
            selected_request: 0,
            request_view_mode: RequestViewMode::Source,
            response_tab: ResponseTab::Body,
            request_scroll: 0,
            response_scroll: 0,
            reveal_secrets: false,
            modal: ModalState::None,
            running: None,
            spinner_tick: 0,
            status_message,
            results: HashMap::new(),
        })
    }

    /// Construct an `AppState` directly from in-memory `.http` source (useful for tests & embedding).
    pub fn from_in_memory(http_file: HttpFile, env_store: EnvStore, env_name: Option<String>) -> Self {
        let options = ExecutionOptions {
            env_name,
            use_cookies: false,
            save_history: false,
            ..ExecutionOptions::default()
        };
        let session = ExecutionSession::new(options, env_store);
        Self {
            workspace_dir: PathBuf::from("."),
            discovered_files: Vec::new(),
            active_file_path: http_file.path.clone(),
            explicit_env_file: None,
            explicit_private_env_file: None,
            http_file,
            session,
            focus: FocusPane::Requests,
            selected_request: 0,
            request_view_mode: RequestViewMode::Source,
            response_tab: ResponseTab::Body,
            request_scroll: 0,
            response_scroll: 0,
            reveal_secrets: false,
            modal: ModalState::None,
            running: None,
            spinner_tick: 0,
            status_message: "Ready".to_string(),
            results: HashMap::new(),
        }
    }

    pub fn requests(&self) -> Vec<&HttpRequest> {
        self.http_file.requests()
    }

    pub fn current_request(&self) -> Option<&HttpRequest> {
        let reqs = self.requests();
        reqs.get(self.selected_request).copied()
    }

    pub fn current_outcome(&self) -> Option<&ExecutionOutcome> {
        let req = self.current_request()?;
        self.results.get(&req.index)
    }

    pub fn resolved_preview(&self) -> Option<ResolvedRequest> {
        let req = self.current_request()?;
        let resolved =
            self.session
                .resolve_request(&self.http_file, req, &IndexMap::new(), &IndexMap::new());
        if self.reveal_secrets {
            Some(resolved)
        } else {
            let secrets = self.session.all_secrets();
            Some(crate::redact::redact_resolved_request(&resolved, &secrets))
        }
    }

    pub fn current_curl(&self) -> String {
        match self.resolved_preview() {
            Some(resolved) => request_to_curl(&resolved),
            None => "No request selected.".to_string(),
        }
    }

    pub fn reload_active_file(&mut self) {
        if let Some(path) = self.active_file_path.clone() {
            match parse_file(&path) {
                Ok(parsed) => {
                    let count = parsed.requests().len();
                    self.http_file = parsed;
                    if self.selected_request >= count && count > 0 {
                        self.selected_request = count - 1;
                    } else if count == 0 {
                        self.selected_request = 0;
                    }
                    self.request_scroll = 0;
                    self.status_message =
                        format!("Reloaded {} ({count} requests)", display_rel(&self.workspace_dir, &path));
                }
                Err(e) => {
                    self.status_message = format!("Reload failed: {e}");
                }
            }
        }
    }

    pub fn switch_file(&mut self, path: PathBuf) {
        self.active_file_path = Some(path.clone());
        self.selected_request = 0;
        self.request_scroll = 0;
        self.response_scroll = 0;
        self.results.clear();

        if let Some(parent) = path.parent() {
            if let Ok(store) = EnvStore::load(
                parent,
                self.explicit_env_file.as_deref(),
                self.explicit_private_env_file.as_deref(),
            ) {
                self.session.env_store = store;
            }
        }
        self.reload_active_file();
    }

    pub fn apply_outcome(&mut self, outcome: ExecutionOutcome) {
        let status_summary = if let Some(err) = &outcome.error {
            format!("{} failed: {err}", outcome.request_name)
        } else if let Some(resp) = &outcome.response {
            let test_info = if outcome.tests.is_empty() {
                String::new()
            } else {
                let passed = outcome.tests.iter().filter(|t| t.passed).count();
                format!(" | tests: {passed}/{}", outcome.tests.len())
            };
            format!(
                "{} -> {} {} ({} ms){test_info}",
                outcome.request_name, resp.status, resp.status_text, resp.duration_ms
            )
        } else {
            format!("{} completed", outcome.request_name)
        };
        self.results.insert(outcome.request_index, outcome);
        self.status_message = status_summary;
        self.response_scroll = 0;
    }

    pub fn env_choices(&self) -> Vec<Option<String>> {
        let mut choices = vec![None];
        for name in self.session.env_store.env_names() {
            choices.push(Some(name));
        }
        choices
    }

    /// Pure key-event state machine (no terminal I/O) for crisp testability.
    pub fn handle_key_event(&mut self, key: KeyEvent) -> AppAction {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return AppAction::Quit;
        }

        // Modal key handling takes precedence
        match self.modal.clone() {
            ModalState::Help => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') | KeyCode::Enter
                ) {
                    self.modal = ModalState::None;
                }
                return AppAction::None;
            }
            ModalState::CurlPreview { scroll } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('c') => {
                        self.modal = ModalState::None;
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        self.modal = ModalState::CurlPreview {
                            scroll: scroll.saturating_add(1),
                        };
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        self.modal = ModalState::CurlPreview {
                            scroll: scroll.saturating_sub(1),
                        };
                    }
                    _ => {}
                }
                return AppAction::None;
            }
            ModalState::EnvPicker { selected } => {
                let choices = self.env_choices();
                let len = choices.len();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => self.modal = ModalState::None,
                    KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                        self.modal = ModalState::EnvPicker {
                            selected: (selected + 1) % len,
                        };
                    }
                    KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                        self.modal = ModalState::EnvPicker {
                            selected: (selected + len - 1) % len,
                        };
                    }
                    KeyCode::Enter => {
                        if let Some(choice) = choices.get(selected) {
                            self.session.options.env_name = choice.clone();
                            self.status_message = format!(
                                "Switched environment to {}",
                                choice.as_deref().unwrap_or("none")
                            );
                        }
                        self.modal = ModalState::None;
                    }
                    _ => {}
                }
                return AppAction::None;
            }
            ModalState::FilePicker { selected } => {
                let len = self.discovered_files.len();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => self.modal = ModalState::None,
                    KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                        self.modal = ModalState::FilePicker {
                            selected: (selected + 1) % len,
                        };
                    }
                    KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                        self.modal = ModalState::FilePicker {
                            selected: (selected + len - 1) % len,
                        };
                    }
                    KeyCode::Enter => {
                        if let Some(path) = self.discovered_files.get(selected).cloned() {
                            self.switch_file(path);
                        }
                        self.modal = ModalState::None;
                    }
                    _ => {}
                }
                return AppAction::None;
            }
            ModalState::None => {}
        }

        // Global shortcuts
        match key.code {
            KeyCode::Char('q') => return AppAction::Quit,
            KeyCode::Char('?') => {
                self.modal = ModalState::Help;
                return AppAction::None;
            }
            KeyCode::Char('e') => {
                let choices = self.env_choices();
                let current_idx = choices
                    .iter()
                    .position(|c| *c == self.session.options.env_name)
                    .unwrap_or(0);
                self.modal = ModalState::EnvPicker {
                    selected: current_idx,
                };
                return AppAction::None;
            }
            KeyCode::Char('f') => {
                let current_idx = self
                    .active_file_path
                    .as_ref()
                    .and_then(|p| self.discovered_files.iter().position(|f| f == p))
                    .unwrap_or(0);
                self.modal = ModalState::FilePicker {
                    selected: current_idx,
                };
                return AppAction::None;
            }
            KeyCode::Char('c') => {
                self.modal = ModalState::CurlPreview { scroll: 0 };
                return AppAction::None;
            }
            KeyCode::Char('v') => {
                self.request_view_mode = match self.request_view_mode {
                    RequestViewMode::Source => RequestViewMode::Resolved,
                    RequestViewMode::Resolved => RequestViewMode::Source,
                };
                self.request_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('s') => {
                self.reveal_secrets = !self.reveal_secrets;
                self.status_message = if self.reveal_secrets {
                    "Private env secrets revealed".to_string()
                } else {
                    "Private env secrets masked".to_string()
                };
                return AppAction::None;
            }
            KeyCode::Char('r') => return AppAction::ReloadFile,
            KeyCode::Char('E') => return AppAction::OpenEditor,
            KeyCode::Char('R') => {
                if self.running.is_none() {
                    return AppAction::RunAll;
                }
                return AppAction::None;
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if self.running.is_none() && self.current_request().is_some() {
                    return AppAction::RunSelected;
                }
                return AppAction::None;
            }
            // Response tab shortcuts 1..5
            KeyCode::Char('1') => {
                self.response_tab = ResponseTab::Body;
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('2') => {
                self.response_tab = ResponseTab::Headers;
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('3') => {
                self.response_tab = ResponseTab::TestsAndLogs;
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('4') => {
                self.response_tab = ResponseTab::Variables;
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('5') => {
                self.response_tab = ResponseTab::Cookies;
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char(']') => {
                self.response_tab = self.response_tab.next();
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Char('[') => {
                self.response_tab = self.response_tab.prev();
                self.response_scroll = 0;
                return AppAction::None;
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    FocusPane::Requests => FocusPane::RequestView,
                    FocusPane::RequestView => FocusPane::ResponseView,
                    FocusPane::ResponseView => FocusPane::Requests,
                };
                return AppAction::None;
            }
            KeyCode::BackTab => {
                self.focus = match self.focus {
                    FocusPane::Requests => FocusPane::ResponseView,
                    FocusPane::RequestView => FocusPane::Requests,
                    FocusPane::ResponseView => FocusPane::RequestView,
                };
                return AppAction::None;
            }
            KeyCode::Left | KeyCode::Char('h') => {
                self.focus = FocusPane::Requests;
                return AppAction::None;
            }
            KeyCode::Right | KeyCode::Char('l') => {
                if self.focus == FocusPane::Requests {
                    self.focus = FocusPane::ResponseView;
                }
                return AppAction::None;
            }
            _ => {}
        }

        // Pane-specific navigation/scrolling
        match self.focus {
            FocusPane::Requests => {
                let len = self.requests().len();
                if len > 0 {
                    match key.code {
                        KeyCode::Down | KeyCode::Char('j') => {
                            self.selected_request = (self.selected_request + 1) % len;
                            self.request_scroll = 0;
                            self.response_scroll = 0;
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            self.selected_request = (self.selected_request + len - 1) % len;
                            self.request_scroll = 0;
                            self.response_scroll = 0;
                        }
                        KeyCode::Char('g') => {
                            self.selected_request = 0;
                            self.request_scroll = 0;
                            self.response_scroll = 0;
                        }
                        KeyCode::Char('G') => {
                            self.selected_request = len - 1;
                            self.request_scroll = 0;
                            self.response_scroll = 0;
                        }
                        _ => {}
                    }
                }
            }
            FocusPane::RequestView => match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.request_scroll = self.request_scroll.saturating_add(1);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.request_scroll = self.request_scroll.saturating_sub(1);
                }
                KeyCode::PageDown => {
                    self.request_scroll = self.request_scroll.saturating_add(10);
                }
                KeyCode::PageUp => {
                    self.request_scroll = self.request_scroll.saturating_sub(10);
                }
                _ => {}
            },
            FocusPane::ResponseView => match key.code {
                KeyCode::Down | KeyCode::Char('j') => {
                    self.response_scroll = self.response_scroll.saturating_add(1);
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    self.response_scroll = self.response_scroll.saturating_sub(1);
                }
                KeyCode::PageDown => {
                    self.response_scroll = self.response_scroll.saturating_add(12);
                }
                KeyCode::PageUp => {
                    self.response_scroll = self.response_scroll.saturating_sub(12);
                }
                KeyCode::Char('g') => {
                    self.response_scroll = 0;
                }
                _ => {}
            },
        }

        AppAction::None
    }
}

pub fn discover_http_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_http_files(root, 0, &mut files);
    files.sort();
    files
}

fn collect_http_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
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
                "target" | ".git" | "node_modules" | ".idea" | "dist" | "build"
            ) {
                continue;
            }
            collect_http_files(&path, depth + 1, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("http") || ext.eq_ignore_ascii_case("rest") {
                out.push(path);
            }
        }
    }
}

pub fn display_rel(base: &Path, path: &Path) -> String {
    path.strip_prefix(base)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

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
                    crate::model::MultipartBody::Text(t) => out.push_str(t),
                    crate::model::MultipartBody::File { path, .. } => {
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
                    crate::model::WsAction::Send(m) => {
                        out.push_str(m);
                        out.push_str("\n===\n");
                    }
                    crate::model::WsAction::WaitForServer => {
                        out.push_str("=== wait-for-server\n");
                    }
                }
            }
        }
    }
    out
}
