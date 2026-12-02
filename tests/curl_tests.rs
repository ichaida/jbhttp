use jbhttp::curl::{curl_to_http, request_to_curl};
use jbhttp::model::{Header, Protocol, RequestBody, ResolvedRequest};
use jbhttp::parse_str;

#[test]
fn converts_post_json_curl_to_http_and_back() {
    let cmd = r#"curl -X POST https://api.example.com/users \
      -H "Accept: application/json" \
      -u admin:secret \
      -d '{"name":"Ada"}'"#;

    let http = curl_to_http(cmd).expect("curl_to_http should succeed");
    assert!(http.starts_with("POST https://api.example.com/users\n"));
    assert!(http.contains("Authorization: Basic YWRtaW46c2VjcmV0"));
    assert!(http.contains("Content-Type: application/json"));
    assert!(http.contains("{\"name\":\"Ada\"}"));

    // Parse back and export to curl
    let parsed = parse_str(&http).unwrap();
    let req = parsed.requests()[0];
    let resolved = ResolvedRequest {
        protocol: req.protocol,
        method: req.method.clone(),
        url: req.url.clone(),
        http_version: req.http_version,
        headers: req.headers.clone(),
        body: req.body.clone(),
    };
    let exported = request_to_curl(&resolved);
    assert!(exported.contains("-X \\\n  POST") || exported.contains("-X"));
    assert!(exported.contains("'https://api.example.com/users'"));
    assert!(exported.contains("Authorization: Basic YWRtaW46c2VjcmV0"));
    assert!(exported.contains("'{\"name\":\"Ada\"}'"));
}

#[test]
fn converts_multipart_and_get_query_curl() {
    let mp = r#"curl -F "name=demo" -F "avatar=@./pic.png" https://example.com/upload"#;
    let http = curl_to_http(mp).unwrap();
    assert!(http.contains("multipart/form-data; boundary=WebAppBoundary"));
    assert!(http.contains("< ./pic.png"));

    let get_q = r#"curl -G -d "page=2" -d "q=rust" https://example.com/search"#;
    let http_get = curl_to_http(get_q).unwrap();
    assert!(http_get.starts_with("GET https://example.com/search?page=2&q=rust\n"));
}

#[test]
fn exports_graphql_to_curl_json_post() {
    let resolved = ResolvedRequest {
        protocol: Protocol::GraphQl,
        method: "GRAPHQL".to_string(),
        url: "https://example.com/graphql".to_string(),
        http_version: None,
        headers: vec![Header {
            name: "Authorization".to_string(),
            value: "Bearer tok".to_string(),
        }],
        body: RequestBody::GraphQl {
            query: "{ viewer { login } }".to_string(),
            variables: Some(r#"{"limit": 5}"#.to_string()),
        },
    };
    let curl = request_to_curl(&resolved);
    assert!(curl.contains("POST"));
    assert!(curl.contains("Content-Type: application/json"));
    assert!(curl.contains("viewer"));
    assert!(curl.contains("\"limit\":5"));
}
