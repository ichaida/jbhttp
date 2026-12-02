use jbhttp::model::*;
use jbhttp::parse_str;
use std::time::Duration;

#[test]
fn parses_directives_multiline_url_and_scripts() {
    let src = r#"
@host = https://api.example.com
={%
function helper() { return 42; }
%}

### List Items
# @name list-items
// @no-redirect
// @no-cookie-jar
# @no-log
# @timeout 30 s
// @connection-timeout 500 ms
# @prompt token Auth token
< {%
request.variables.set("limit", "10");
%}
GET {{host}}/items
    ?limit={{limit}}
    &sort=asc HTTP/2
Accept: application/json
Authorization: Basic alice secret

> {%
client.test("ok", () => client.assert(response.status === 200));
%}
>> ./out/items.json
"#;

    let file = parse_str(src).expect("parse should succeed");
    assert_eq!(file.variables.get("host").map(String::as_str), Some("https://api.example.com"));
    assert_eq!(file.file_scripts.len(), 1);

    let reqs = file.requests();
    assert_eq!(reqs.len(), 1);
    let r = reqs[0];
    assert_eq!(r.name, "list-items");
    assert_eq!(r.method, "GET");
    assert_eq!(r.url, "{{host}}/items?limit={{limit}}&sort=asc");
    assert_eq!(r.http_version, Some(HttpVersion::Http2));
    assert!(r.directives.no_redirect);
    assert!(r.directives.no_cookie_jar);
    assert!(r.directives.no_log);
    assert_eq!(r.directives.timeout, Some(Duration::from_secs(30)));
    assert_eq!(r.directives.connection_timeout, Some(Duration::from_millis(500)));
    assert_eq!(r.directives.prompts.len(), 1);
    assert_eq!(r.directives.prompts[0].variable, "token");
    assert_eq!(r.headers.len(), 2);
    assert_eq!(r.pre_scripts.len(), 1);
    assert_eq!(r.response_handlers.len(), 1);
    let redir = r.output_redirect.as_ref().expect("redirect expected");
    assert_eq!(redir.path, "./out/items.json");
    assert!(!redir.overwrite);
}

#[test]
fn parses_short_get_custom_method_and_file_body() {
    let src = r#"
https://example.com/health

### Custom method with file body
PURGE https://example.com/cache HTTP/2 (Prior Knowledge)
Content-Type: application/json

<@ ./body.json
>>! ./cache-resp.json
"#;

    let file = parse_str(src).unwrap();
    let reqs = file.requests();
    assert_eq!(reqs.len(), 2);

    assert_eq!(reqs[0].method, "GET");
    assert_eq!(reqs[0].url, "https://example.com/health");
    assert_eq!(reqs[0].name, "#1");

    assert_eq!(reqs[1].method, "PURGE");
    assert_eq!(reqs[1].http_version, Some(HttpVersion::Http2PriorKnowledge));
    match &reqs[1].body {
        RequestBody::File {
            path,
            substitute_vars,
        } => {
            assert_eq!(path, "./body.json");
            assert!(*substitute_vars);
        }
        other => panic!("expected file body, got {other:?}"),
    }
    assert!(reqs[1].output_redirect.as_ref().unwrap().overwrite);
}

#[test]
fn parses_multipart_graphql_websocket_and_run_import() {
    let src = r#"
import ./shared.http

### Multipart upload
POST https://example.com/upload
Content-Type: multipart/form-data; boundary=WebAppBoundary

--WebAppBoundary
Content-Disposition: form-data; name="title"

Hello World
--WebAppBoundary
Content-Disposition: form-data; name="file"; filename="doc.txt"
Content-Type: text/plain

< ./doc.txt
--WebAppBoundary--

### GraphQL query
GRAPHQL https://example.com/graphql

query GetUser($id: ID!) {
  user(id: $id) {
    name
  }
}

{
  "id": "42"
}

### WebSocket chat
WEBSOCKET ws://localhost:9000/ws
X-Client: jbhttp

hello
===
=== wait-for-server
ping
=== wait-for-server

### Run imported request
run #AuthLogin (@host=staging.example.com, @user=bob)
"#;

    let file = parse_str(src).unwrap();
    assert_eq!(file.imports, vec!["./shared.http"]);

    let reqs = file.requests();
    assert_eq!(reqs.len(), 3);

    // Multipart
    match &reqs[0].body {
        RequestBody::Multipart { boundary, parts } => {
            assert_eq!(boundary, "WebAppBoundary");
            assert_eq!(parts.len(), 2);
            assert!(matches!(&parts[0].body, MultipartBody::Text(t) if t.trim() == "Hello World"));
            assert!(matches!(&parts[1].body, MultipartBody::File { path, .. } if path == "./doc.txt"));
        }
        other => panic!("expected multipart, got {other:?}"),
    }

    // GraphQL
    assert_eq!(reqs[1].protocol, Protocol::GraphQl);
    match &reqs[1].body {
        RequestBody::GraphQl { query, variables } => {
            assert!(query.contains("query GetUser"));
            assert!(variables.as_deref().unwrap().contains("\"id\": \"42\""));
        }
        other => panic!("expected graphql, got {other:?}"),
    }

    // WebSocket
    assert_eq!(reqs[2].protocol, Protocol::WebSocket);
    match &reqs[2].body {
        RequestBody::WebSocket(actions) => {
            assert_eq!(
                actions,
                &vec![
                    WsAction::Send("hello".to_string()),
                    WsAction::WaitForServer,
                    WsAction::Send("ping".to_string()),
                    WsAction::WaitForServer,
                ]
            );
        }
        other => panic!("expected websocket actions, got {other:?}"),
    }

    // Run directive
    let run_items: Vec<&RunDirective> = file
        .items
        .iter()
        .filter_map(|i| match i {
            FileItem::Run(r) => Some(r),
            _ => None,
        })
        .collect();
    assert_eq!(run_items.len(), 1);
    assert_eq!(
        run_items[0].target,
        RunTarget::NamedRequest("AuthLogin".to_string())
    );
    assert_eq!(
        run_items[0].overrides.get("host").map(String::as_str),
        Some("staging.example.com")
    );
    assert_eq!(
        run_items[0].overrides.get("user").map(String::as_str),
        Some("bob")
    );
}
