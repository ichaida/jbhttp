use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

/// A parsed `.http` or `.rest` file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HttpFile {
    pub path: Option<PathBuf>,
    /// File-level in-place variables (`@var = value`).
    pub variables: IndexMap<String, String>,
    /// File-wide JavaScript prelude blocks (`={% ... %}`).
    pub file_scripts: Vec<String>,
    /// Imported `.http` files (`import ./foo.http`).
    pub imports: Vec<String>,
    /// Ordered list of items (requests or `run` directives).
    pub items: Vec<FileItem>,
}

impl HttpFile {
    /// Return only the HTTP/GraphQL/WebSocket requests in order.
    pub fn requests(&self) -> Vec<&HttpRequest> {
        self.items
            .iter()
            .filter_map(|item| match item {
                FileItem::Request(r) => Some(r),
                FileItem::Run(_) => None,
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum FileItem {
    Request(HttpRequest),
    Run(RunDirective),
}

/// `run ./other.http` or `run #RequestName (@host=example.com, @user=alice)`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunDirective {
    pub line: usize,
    pub target: RunTarget,
    pub overrides: IndexMap<String, String>,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RunTarget {
    File(String),
    NamedRequest(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    Http,
    GraphQl,
    WebSocket,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HttpVersion {
    #[default]
    Http11,
    Http2,
    Http2PriorKnowledge,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Directives {
    pub name: Option<String>,
    pub no_redirect: bool,
    pub no_cookie_jar: bool,
    pub no_log: bool,
    pub no_auto_encoding: bool,
    pub timeout: Option<Duration>,
    pub connection_timeout: Option<Duration>,
    pub prompts: Vec<PromptDirective>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptDirective {
    pub variable: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ScriptSource {
    Inline(String),
    File(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputRedirect {
    pub path: String,
    /// `true` for `>>!`, `false` for `>>`
    pub overwrite: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RequestBody {
    Empty,
    Text(String),
    /// `< ./file.json` (substitute = false) or `<@ ./file.json` (substitute = true)
    File {
        path: String,
        substitute_vars: bool,
    },
    Multipart {
        boundary: String,
        parts: Vec<MultipartPart>,
    },
    GraphQl {
        query: String,
        variables: Option<String>,
    },
    WebSocket(Vec<WsAction>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultipartPart {
    pub headers: Vec<Header>,
    pub body: MultipartBody,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MultipartBody {
    Text(String),
    File { path: String, substitute_vars: bool },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum WsAction {
    Send(String),
    WaitForServer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpRequest {
    /// 1-based positional index among requests in the file.
    pub index: usize,
    /// Effective display name (from `# @name`, `### Title`, or `#<index>`).
    pub name: String,
    /// 1-based line number where this request block starts.
    pub line: usize,
    pub protocol: Protocol,
    pub method: String,
    pub url: String,
    pub http_version: Option<HttpVersion>,
    pub headers: Vec<Header>,
    pub body: RequestBody,
    pub directives: Directives,
    /// Variables declared inside this request section (`@var = value`).
    pub local_variables: IndexMap<String, String>,
    pub pre_scripts: Vec<ScriptSource>,
    pub response_handlers: Vec<ScriptSource>,
    pub output_redirect: Option<OutputRedirect>,
    /// Original raw text block from the `.http` file (useful for TUI/editor & history).
    pub raw_source: String,
}

/// Resolved request ready to be dispatched (or displayed in TUI Resolved Preview).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedRequest {
    pub protocol: Protocol,
    pub method: String,
    pub url: String,
    pub http_version: Option<HttpVersion>,
    pub headers: Vec<Header>,
    pub body: RequestBody,
}

/// Result of running a single `client.test(...)` block.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub error: Option<String>,
}

/// Response returned by an HTTP, GraphQL, or WebSocket execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub version: String,
    pub headers: Vec<Header>,
    pub body: String,
    pub body_bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub charset: Option<String>,
    pub duration_ms: u128,
    pub ws_messages: Vec<WsTranscriptEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WsTranscriptEntry {
    pub direction: WsDirection,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WsDirection {
    Sent,
    Received,
}

/// Complete outcome of executing a single request (including pre/post scripts & redirects).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionOutcome {
    pub request_name: String,
    pub request_index: usize,
    pub resolved: ResolvedRequest,
    pub response: Option<HttpResponse>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub saved_output_path: Option<PathBuf>,
    pub error: Option<String>,
}

impl ExecutionOutcome {
    pub fn is_success(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(|t| t.passed)
    }
}
