# JavaScript Scripting API

`jbhttp` embeds **`boa_engine`**, a pure-Rust ES2023 JavaScript engine, to run JetBrains HTTP Client scripts with zero external runtime dependencies.

## Script Placement

| Phase | Inline Syntax | External File |
| --- | --- | --- |
| **File-wide prelude** | `={% ... %}` | — |
| **Pre-request** (before request line) | `< {% ... %}` | `< ./scripts/pre.js` |
| **Response handler** (after request body) | `> {% ... %}` | `> ./scripts/post.js` |

## `client` Object

| Method | Behavior |
| --- | --- |
| `client.global.set(name, value)` | Store a session-scoped variable available as `{{name}}` in later requests |
| `client.global.get(name)` | Retrieve a session variable (or `null`) |
| `client.global.isEmpty()` | Returns `true` if no global variables are set |
| `client.global.clear(name)` | Remove a single global variable |
| `client.global.clearAll()` | Clear all global variables |
| `client.test(name, fn)` | Execute a named test; catches assertion errors and records pass/fail |
| `client.assert(condition, message)` | Throw an assertion error if `condition` is falsy |
| `client.log(...args)` / `console.log(...)` | Append formatted log output shown in CLI, TUI, and Desktop Services panel |
| `client.exit()` | Immediately abort remaining requests in the current execution |

## `request` Object

Available in both pre-request and response handler scripts:

- `request.method` — HTTP method string
- `request.url.getRaw()` / `request.url.tryGetSubstituted()`
- `request.headers.findByName(name)` / `request.headers.all()`
- `request.body.getRaw()` / `request.body.tryGetSubstituted()`
- `request.variables.set(name, value)` / `request.variables.get(name)` — per-request variables (higher precedence than `client.global` and environments)
- `request.environment.get(name)` — read merged public/private environment variables

## `response` Object

Available in response handler scripts:

- `response.status` — Numeric HTTP status code (e.g. `200`, `201`, `302`)
- `response.statusText` — Reason phrase (e.g. `"OK"`)
- `response.body` — Automatically parsed as a JS object/array when the response is JSON; raw string otherwise
- `response.rawBody` — Always the raw response string
- `response.headers.valueOf(name)` — Case-insensitive first header value (or `null`)
- `response.headers.valuesOf(name)` — Case-insensitive array of all matching header values
- `response.contentType` — `{ mimeType, charset }`
- `response.wsMessages` — Array of `{ direction: "Sent" | "Received", message }` for WebSocket executions

## Built-in Helpers

- **`jsonPath(obj, expr)`**: Evaluates JSONPath expressions (backed by `serde_json_path`). Definite paths like `"$.data.token"` return the matched value directly; indefinite/wildcard paths like `"$.items[*].id"` return an array.
- **`await sleep(ms)`** / **`sleep(ms)`**: Pause execution in milliseconds (top-level `await` is supported automatically).
- **`btoa(str)`** / **`atob(str)`**: Base64 encode/decode helpers.

## Example: Chaining Requests with Tests

```http
### Login
< {%
request.variables.set("nonce", "req-" + Date.now());
%}
POST {{baseUrl}}/auth/login
X-Nonce: {{nonce}}
Content-Type: application/json

{"username": "{{user}}", "password": "{{pass}}"}

> {%
client.test("Authenticated", () => {
    client.assert(response.status === 200, "Expected HTTP 200");
    const token = jsonPath(response.body, "$.access_token");
    client.assert(Boolean(token), "Missing access_token");
    client.global.set("token", token);
});
client.log("Captured token successfully");
%}

### Call Protected Endpoint
GET {{baseUrl}}/me
Authorization: Bearer {{token}}
```
