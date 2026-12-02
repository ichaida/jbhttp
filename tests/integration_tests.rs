use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use jbhttp::{parse_file, parse_str, EnvStore, ExecutionOptions, ExecutionSession};
use serde_json::json;
use std::net::SocketAddr;
use tempfile::TempDir;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

async fn start_mock_http_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let io = TokioIo::new(stream);
            tokio::spawn(async move {
                let _ = http1::Builder::new()
                    .serve_connection(io, service_fn(handle_mock_http))
                    .await;
            });
        }
    });

    addr
}

async fn handle_mock_http(
    req: Request<hyper::body::Incoming>,
) -> std::result::Result<Response<Full<Bytes>>, hyper::Error> {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let query = req.uri().query().unwrap_or("").to_string();
    let auth = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let cookie = req
        .headers()
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let custom_hdr = req
        .headers()
        .get("x-custom")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let body_bytes = req.into_body().collect().await?.to_bytes();
    let body_str = String::from_utf8_lossy(&body_bytes).into_owned();

    match path.as_str() {
        "/login" => {
            let payload = json!({
                "token": "secret-jwt-999",
                "user": "alice",
                "authHeader": auth
            })
            .to_string();
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .header("set-cookie", "session_id=abc123; Path=/")
                .body(Full::new(Bytes::from(payload)))
                .unwrap())
        }
        "/me" => {
            let payload = json!({
                "method": method,
                "auth": auth,
                "cookie": cookie,
                "query": query,
                "custom": custom_hdr
            })
            .to_string();
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(payload)))
                .unwrap())
        }
        "/redirect" => Ok(Response::builder()
            .status(StatusCode::FOUND)
            .header("location", "/me")
            .body(Full::new(Bytes::from("redirecting")))
            .unwrap()),
        "/echo" => {
            let payload = json!({
                "method": method,
                "body": body_str,
                "custom": custom_hdr
            })
            .to_string();
            Ok(Response::builder()
                .status(StatusCode::CREATED)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(payload)))
                .unwrap())
        }
        "/graphql" => {
            let parsed: serde_json::Value =
                serde_json::from_str(&body_str).unwrap_or_else(|_| json!({}));
            let resp = json!({
                "data": {
                    "receivedQuery": parsed["query"],
                    "receivedVars": parsed["variables"]
                }
            })
            .to_string();
            Ok(Response::builder()
                .status(StatusCode::OK)
                .header("content-type", "application/json")
                .body(Full::new(Bytes::from(resp)))
                .unwrap())
        }
        "/oauth/token" => {
            // Verify client_credentials or password grant form body
            if body_str.contains("grant_type=client_credentials")
                && body_str.contains("client_id=svc-client")
                && body_str.contains("client_secret=top-secret-client-cred")
            {
                let payload = json!({
                    "access_token": "oauth2-live-access-token-xyz",
                    "id_token": "oauth2-live-id-token-abc",
                    "token_type": "Bearer",
                    "expires_in": 3600
                })
                .to_string();
                Ok(Response::builder()
                    .status(StatusCode::OK)
                    .header("content-type", "application/json")
                    .body(Full::new(Bytes::from(payload)))
                    .unwrap())
            } else {
                Ok(Response::builder()
                    .status(StatusCode::UNAUTHORIZED)
                    .body(Full::new(Bytes::from("invalid_client")))
                    .unwrap())
            }
        }
        _ => Ok(Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Full::new(Bytes::from("not found")))
            .unwrap()),
    }
}

async fn start_mock_ws_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                if let Ok(mut ws) = tokio_tungstenite::accept_async(stream).await {
                    while let Some(Ok(msg)) = ws.next().await {
                        if let Message::Text(txt) = msg {
                            let reply = format!("echo:{txt}");
                            let _ = ws.send(Message::Text(reply.into())).await;
                        }
                    }
                }
            });
        }
    });

    addr
}

#[tokio::test]
async fn end_to_end_http_scripts_env_cookies_redirects_and_output() {
    let addr = start_mock_http_server().await;
    let tmp = TempDir::new().unwrap();

    // Public + private environment files (private overrides secret)
    std::fs::write(
        tmp.path().join("http-client.env.json"),
        json!({
            "test": {
                "baseUrl": format!("http://{addr}"),
                "secret": "public-value"
            }
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        tmp.path().join("http-client.private.env.json"),
        json!({
            "test": {
                "secret": "private-override"
            }
        })
        .to_string(),
    )
    .unwrap();

    // Input payload template for `<@ ./payload.json`
    std::fs::write(
        tmp.path().join("payload.json"),
        r#"{"greeting":"hello {{secret}}","uuid":"{{$uuid}}"}"#,
    )
    .unwrap();

    let http_path = tmp.path().join("suite.http");
    std::fs::write(
        &http_path,
        r#"
### Step 1: Login with Basic auth, capture token via jsonPath & store cookie
# @name login
POST {{baseUrl}}/login
Authorization: Basic alice wonderland

> {%
client.test("Login succeeded", () => {
    client.assert(response.status === 200, "Expected 200");
    client.assert(response.body.authHeader === "Basic YWxpY2U6d29uZGVybGFuZA==", "Basic auth mismatch");
});
const tok = jsonPath(response.body, "$.token");
client.global.set("authToken", tok);
client.log("Saved token:", tok);
%}
>> ./saved/login.json

### Step 2: Authenticated call using client.global token, pre-request script, and cookie jar
# @name me
< {%
request.variables.set("dynHdr", "pre-" + request.environment.get("secret"));
%}
GET {{baseUrl}}/me
    ?env={{secret}}
Authorization: Bearer {{authToken}}
X-Custom: {{dynHdr}}

> {%
client.test("Bearer & cookie sent", () => {
    client.assert(response.body.auth === "Bearer secret-jwt-999", "Wrong bearer: " + response.body.auth);
    client.assert(response.body.cookie.includes("session_id=abc123"), "Missing cookie: " + response.body.cookie);
    client.assert(response.body.custom === "pre-private-override", "Wrong pre-script var");
});
%}

### Step 3: @no-redirect returns 302
# @name no-redir
// @no-redirect
GET {{baseUrl}}/redirect

> {%
client.test("Did not follow redirect", () => {
    client.assert(response.status === 302, "Expected 302, got " + response.status);
    client.assert(response.headers.valueOf("location") === "/me", "Expected Location /me");
});
%}

### Step 4: File body with variable substitution + >>! overwrite
# @name echo-file
POST {{baseUrl}}/echo
Content-Type: application/json

<@ ./payload.json

> {%
client.test("Substituted file body", () => {
    client.assert(response.status === 201, "Expected 201");
    client.assert(response.body.body.includes("hello private-override"), "Missing env substitution");
});
%}
>>! ./saved/echo.json

### Step 5: GraphQL request
# @name gql
GRAPHQL {{baseUrl}}/graphql

query Hello($name: String!) {
  hello(name: $name)
}

{
  "name": "{{secret}}"
}

> {%
client.test("GraphQL vars sent", () => {
    client.assert(response.status === 200);
    client.assert(response.body.data.receivedVars.name === "private-override");
});
%}
"#,
    )
    .unwrap();

    let env_store = EnvStore::load(tmp.path(), None, None).unwrap();
    let opts = ExecutionOptions {
        env_name: Some("test".to_string()),
        project_root: tmp.path().to_path_buf(),
        use_cookies: true,
        save_history: true,
        ..ExecutionOptions::default()
    };
    let mut session = ExecutionSession::new(opts, env_store);
    let file = parse_file(&http_path).unwrap();

    let outcomes = session.execute_file(&file, None, None).await.unwrap();
    assert_eq!(outcomes.len(), 5);
    for o in &outcomes {
        assert!(
            o.is_success(),
            "Request '{}' failed: error={:?}, tests={:?}",
            o.request_name,
            o.error,
            o.tests
        );
    }

    // Verify output redirection files created & >> auto-increments on second run
    assert!(tmp.path().join("saved/login.json").exists());
    assert!(tmp.path().join("saved/echo.json").exists());
    let second_run = session.execute_file(&file, Some("login"), None).await.unwrap();
    assert_eq!(second_run.len(), 1);
    assert!(tmp.path().join("saved/login-1.json").exists());

    // Verify cookie jar & history files persisted, and private secrets are redacted in history
    assert!(tmp.path().join(".idea/httpRequests/http-client.cookies").exists());
    let history_path = tmp.path().join(".idea/httpRequests/http-requests-log.http");
    assert!(history_path.exists());
    let history_text = std::fs::read_to_string(&history_path).unwrap();
    assert!(
        !history_text.contains("private-override"),
        "Private secret leaked into history log:\n{history_text}"
    );
    assert!(history_text.contains("***REDACTED***"));
}

#[test]
fn private_env_shared_inheritance_and_missing_explicit_file_error() {
    let tmp = TempDir::new().unwrap();
    std::fs::write(
        tmp.path().join("http-client.env.json"),
        json!({
            "$shared": {
                "common": "shared-public",
                "overrideMe": "public-shared"
            },
            "dev": {
                "host": "https://dev.example.com"
            }
        })
        .to_string(),
    )
    .unwrap();
    std::fs::write(
        tmp.path().join("http-client.private.env.json"),
        json!({
            "$shared": {
                "overrideMe": "private-shared",
                "apiKey": "shared-secret",
                "SSLConfiguration": {
                    "verifyHostCertificate": false
                }
            },
            "dev": {
                "apiKey": "dev-secret"
            }
        })
        .to_string(),
    )
    .unwrap();

    let store = EnvStore::load(tmp.path(), None, None).unwrap();
    assert_eq!(store.env_names(), vec!["dev".to_string()]);
    let vars = store.merged_vars(Some("dev"));
    assert_eq!(vars.get("common").map(String::as_str), Some("shared-public"));
    assert_eq!(vars.get("overrideMe").map(String::as_str), Some("private-shared"));
    assert_eq!(vars.get("apiKey").map(String::as_str), Some("dev-secret"));
    assert!(!store.ssl_config(Some("dev")).verify_host_certificate);
    assert_eq!(store.private_base_dir(), Some(tmp.path()));

    // Missing explicit private env file must return an error
    let missing = tmp.path().join("does-not-exist.private.env.json");
    let err = EnvStore::load(tmp.path(), None, Some(&missing));
    assert!(err.is_err(), "expected error for missing explicit private env file");
}

#[tokio::test]
async fn oauth2_security_auth_fetches_caches_and_redacts_token() {
    let addr = start_mock_http_server().await;
    let tmp = TempDir::new().unwrap();

    // Public env defines Token URL & Client ID; private env holds Client Secret
    std::fs::write(
        tmp.path().join("http-client.env.json"),
        json!({
            "prod": {
                "baseUrl": format!("http://{addr}"),
                "Security": {
                    "Auth": {
                        "my-oauth": {
                            "Type": "OAuth2",
                            "Grant Type": "Client Credentials",
                            "Token URL": format!("http://{addr}/oauth/token"),
                            "Client ID": "svc-client",
                            "Scope": "read:all"
                        }
                    }
                }
            }
        })
        .to_string(),
    )
    .unwrap();

    std::fs::write(
        tmp.path().join("http-client.private.env.json"),
        json!({
            "prod": {
                "Security": {
                    "Auth": {
                        "my-oauth": {
                            "Client Secret": "top-secret-client-cred"
                        }
                    }
                }
            }
        })
        .to_string(),
    )
    .unwrap();

    let http_path = tmp.path().join("oauth.http");
    std::fs::write(
        &http_path,
        r#"
### Protected API with OAuth2
GET {{baseUrl}}/me
Authorization: Bearer {{$auth.token("my-oauth")}}
X-Custom: {{$auth.idToken("my-oauth")}}

> {%
client.test("OAuth2 token injected", () => {
    client.assert(response.status === 200);
    client.assert(response.body.auth === "Bearer oauth2-live-access-token-xyz");
    client.assert(response.body.custom === "oauth2-live-id-token-abc");
});
%}
"#,
    )
    .unwrap();

    let env_store = EnvStore::load(tmp.path(), None, None).unwrap();
    let opts = ExecutionOptions {
        env_name: Some("prod".to_string()),
        project_root: tmp.path().to_path_buf(),
        use_cookies: true,
        save_history: true,
        ..ExecutionOptions::default()
    };
    let mut session = ExecutionSession::new(opts, env_store);
    let file = parse_file(&http_path).unwrap();

    let outcomes = session.execute_file(&file, None, None).await.unwrap();
    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].is_success(), "{:?}", outcomes[0]);

    // Verify acquired OAuth tokens are redacted in history log & permissions are 0600 on Unix
    let history_path = tmp.path().join(".idea/httpRequests/http-requests-log.http");
    let history = std::fs::read_to_string(&history_path).unwrap();
    assert!(!history.contains("oauth2-live-access-token-xyz"));
    assert!(!history.contains("oauth2-live-id-token-abc"));
    assert!(history.contains("***REDACTED***"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&history_path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "history log should have 0600 permissions");
    }
}

#[test]
fn der_cert_converts_to_pem_and_p12_returns_actionable_error() {
    let tmp = TempDir::new().unwrap();
    let der_path = tmp.path().join("cert.der");
    std::fs::write(&der_path, [0x30u8, 0x82, 0x01, 0x0a]).unwrap();

    let ssl = jbhttp::env::SslConfig::default();
    let spec = jbhttp::env::CertSpec {
        path: "cert.der".to_string(),
        format: Some("DER".to_string()),
    };
    let pem = jbhttp::executor::http::load_client_identity_pem(tmp.path(), &ssl, &spec).unwrap();
    let pem_str = String::from_utf8(pem).unwrap();
    assert!(pem_str.starts_with("-----BEGIN CERTIFICATE-----\n"));
    assert!(pem_str.contains("-----END CERTIFICATE-----"));

    let p12_spec = jbhttp::env::CertSpec {
        path: "client.p12".to_string(),
        format: Some("P12".to_string()),
    };
    let err = jbhttp::executor::http::load_client_identity_pem(tmp.path(), &ssl, &p12_spec)
        .unwrap_err()
        .to_string();
    assert!(err.contains("openssl pkcs12"), "unexpected error: {err}");
}

#[tokio::test]
async fn end_to_end_run_import_and_websocket() {
    let http_addr = start_mock_http_server().await;
    let ws_addr = start_mock_ws_server().await;
    let tmp = TempDir::new().unwrap();

    std::fs::write(
        tmp.path().join("shared.http"),
        r#"
### Reusable echo
# @name shared-echo
POST {{baseUrl}}/echo
X-Custom: {{tag}}

hello {{tag}}
"#,
    )
    .unwrap();

    let main_path = tmp.path().join("main.http");
    std::fs::write(
        &main_path,
        format!(
            r#"
@baseUrl = http://{http_addr}
import ./shared.http

run #shared-echo (@tag=override-42)

### WebSocket Echo
# @name ws-echo
WEBSOCKET ws://{ws_addr}/chat

hello ws
===
=== wait-for-server
second msg
=== wait-for-server

> {{%
client.test("Received both WS replies", () => {{
    client.assert(response.wsMessages.length === 4, "Expected 4 transcript entries");
    client.assert(response.body.includes("echo:hello ws"));
    client.assert(response.body.includes("echo:second msg"));
}});
%}}
"#
        ),
    )
    .unwrap();

    let opts = ExecutionOptions {
        project_root: tmp.path().to_path_buf(),
        use_cookies: false,
        save_history: false,
        ..ExecutionOptions::default()
    };
    let mut session = ExecutionSession::new(opts, EnvStore::default());
    let file = parse_file(&main_path).unwrap();
    let outcomes = session.execute_file(&file, None, None).await.unwrap();

    assert_eq!(outcomes.len(), 2);
    assert!(outcomes[0].is_success(), "{:?}", outcomes[0]);
    assert!(outcomes[0]
        .response
        .as_ref()
        .unwrap()
        .body
        .contains("override-42"));
    assert!(outcomes[1].is_success(), "{:?}", outcomes[1]);
}

#[tokio::test]
async fn failing_js_assertion_marks_outcome_failed() {
    let addr = start_mock_http_server().await;
    let src = format!(
        r#"
GET http://{addr}/me

> {{%
client.test("Will fail", () => {{
    client.assert(response.status === 418, "Expected teapot");
}});
%}}
"#
    );
    let file = parse_str(&src).unwrap();
    let opts = ExecutionOptions {
        use_cookies: false,
        save_history: false,
        ..ExecutionOptions::default()
    };
    let mut session = ExecutionSession::new(opts, EnvStore::default());
    let outcomes = session.execute_file(&file, None, None).await.unwrap();
    assert_eq!(outcomes.len(), 1);
    assert!(!outcomes[0].is_success());
    assert_eq!(outcomes[0].tests.len(), 1);
    assert!(!outcomes[0].tests[0].passed);
    assert_eq!(
        outcomes[0].tests[0].error.as_deref(),
        Some("Expected teapot")
    );
}
