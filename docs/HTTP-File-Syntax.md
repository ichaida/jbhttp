# HTTP File Syntax Reference

`jbhttp` parses standard JetBrains `.http` and `.rest` files.

## Request Separators & Comments

Separate multiple requests in one file using `###` (with an optional title). Single-line comments start with `#` or `//`.

```http
### Get Users
# Standard comment
// Also a comment
GET https://api.example.com/users
Accept: application/json
```

## Request Line & HTTP Versions

```http
METHOD Request-URI [HTTP/1.1 | HTTP/2 | HTTP/2 (Prior Knowledge)]
```

- **Standard & custom methods**: `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`, or any uppercase custom method (`PURGE`, `PROPFIND`, `MKCOL`).
- **Short GET form**: Omit the method to default to `GET` (or `WEBSOCKET` for `ws://`/`wss://`):
  ```http
  https://api.example.com/health
  ```
- **Multi-line URLs / query parameters**: Indent continuation lines right below the request line:
  ```http
  GET https://api.example.com/posts
      ?userId=1
      &_limit=10
  ```

## Request Directives

Place directives in comments above a request:

| Directive | Description |
| --- | --- |
| `# @name foo` or `# @name = foo` | Names the request for `--name foo` and `run #foo` |
| `# @no-redirect` | Return 3xx responses instead of following redirects |
| `# @no-cookie-jar` | Skip sending/saving cookies for this request |
| `# @no-log` | Skip writing this request to `.idea/httpRequests/http-requests-log.http` |
| `# @no-auto-encoding` | Preserve URL/query characters without automatic percent-encoding |
| `# @timeout 30 s` | Packet read timeout (`ms`, `s`, `m`; default unit is seconds) |
| `# @connection-timeout 5 s` | TCP/TLS connect timeout (`ms`, `s`, `m`) |
| `# @prompt var Description` | Documents a variable expected from the caller/environment |

## Headers & Basic Auth

```http
Accept: application/json
Authorization: Basic alice secret
```

When `Authorization: Basic` receives plaintext `username password` (or `username:password`), `jbhttp` Base64-encodes it automatically.

## Request Bodies & File Redirection

- **Inline body**: Add a blank line after headers, then write JSON, XML, form-urlencoded, or plain text.
- **Raw file body**: `< ./payload.json` sends the file bytes verbatim.
- **Template file body**: `<@ ./payload.json` interpolates `{{variables}}` inside the file before sending.
- **Output redirection**:
  - `>> ./responses/out.json` saves the response body, auto-suffixing `out-1.json`, `out-2.json` on collision.
  - `>>! ./responses/out.json` overwrites the file.

## Multipart Form-Data

```http
POST {{baseUrl}}/upload
Content-Type: multipart/form-data; boundary=WebAppBoundary

--WebAppBoundary
Content-Disposition: form-data; name="title"

Demo Upload
--WebAppBoundary
Content-Disposition: form-data; name="file"; filename="report.pdf"
Content-Type: application/pdf

< ./report.pdf
--WebAppBoundary--
```

## GraphQL

Use the `GRAPHQL` keyword with a query and an optional blank-line-separated JSON variables object:

```http
GRAPHQL {{baseUrl}}/graphql
Authorization: Bearer {{token}}

query GetUser($id: ID!) {
  user(id: $id) {
    id
    name
  }
}

{
  "id": "42"
}
```

`jbhttp` converts this into a `POST` request with `Content-Type: application/json` and `{"query": ..., "variables": ...}`.

## WebSocket

Use `WEBSOCKET` with `===` to delimit outgoing messages and `=== wait-for-server` to await an incoming server frame:

```http
WEBSOCKET ws://localhost:8080/ws
X-Client: jbhttp

{"type": "subscribe", "channel": "prices"}
===
=== wait-for-server
{"type": "ping"}
=== wait-for-server
```

## In-Place Variables, Shared Preludes & Composition

- **In-place variables**: `@apiVersion = v1` (file-level or request-section scoped).
- **File-wide JS prelude**: `={% function assertOk() { ... } %}` runs before every pre-request and response handler in that file.
- **Import & Run**:
  ```http
  import ./auth.http

  run #Login (@host=staging.example.com, @user=ci-bot)
  run ./smoke-suite.http
  ```
