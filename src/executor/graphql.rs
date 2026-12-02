use crate::cookies::CookieJar;
use crate::error::{JbHttpError, Result};
use crate::executor::http::{execute_http, HttpExecConfig};
use crate::model::{Header, HttpResponse, Protocol, RequestBody, ResolvedRequest};
use crate::variables::VariableContext;
use serde_json::{json, Value};

/// Convert a `GRAPHQL` request into a standard `POST` with JSON `{ "query": ..., "variables": ... }`.
pub async fn execute_graphql(
    resolved: &ResolvedRequest,
    vars: &VariableContext,
    cookies: &mut CookieJar,
    cfg: &HttpExecConfig<'_>,
) -> Result<HttpResponse> {
    let (query, variables_str) = match &resolved.body {
        RequestBody::GraphQl { query, variables } => (query.clone(), variables.clone()),
        RequestBody::Text(t) => (t.clone(), None),
        _ => (String::new(), None),
    };

    let mut payload = json!({ "query": query });
    if let Some(vars_json) = variables_str {
        if !vars_json.trim().is_empty() {
            let parsed_vars: Value = serde_json::from_str(&vars_json).map_err(|e| {
                JbHttpError::Http(format!("Invalid GraphQL variables JSON: {e}"))
            })?;
            payload["variables"] = parsed_vars;
        }
    }

    let mut headers = resolved.headers.clone();
    if !headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("content-type"))
    {
        headers.push(Header {
            name: "Content-Type".to_string(),
            value: "application/json".to_string(),
        });
    }

    let http_req = ResolvedRequest {
        protocol: Protocol::Http,
        method: "POST".to_string(),
        url: resolved.url.clone(),
        http_version: resolved.http_version,
        headers,
        body: RequestBody::Text(payload.to_string()),
    };

    execute_http(&http_req, vars, cookies, cfg).await
}
