# `jbhttp` — JetBrains HTTP Client in Rust

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)

A fast, standalone Rust implementation of the [JetBrains HTTP Client](https://www.jetbrains.com/help/idea/http-client-in-product-code-editor.html) featuring a **reusable Rust library**, an **`ijhttp`-compatible CLI runner**, and an interactive **[Ratatui](https://ratatui.rs/) Terminal UI**.

Run, test, and inspect `.http` and `.rest` files anywhere — in your terminal, CI/CD pipelines, or embedded inside your own Rust tools — without needing a JVM or IDE open.

---

## Features

- **Full `.http` / `.rest` Syntax Support**
  - Request separators (`###` with optional titles), `#` / `//` comments, standard & custom HTTP methods, short `GET` form, `HTTP/1.1`, `HTTP/2`, and `HTTP/2 (Prior Knowledge)`, and multi-line indented URLs/query params.
  - Directives: `@name`, `@no-redirect`, `@no-cookie-jar`, `@no-log`, `@no-auto-encoding`, `@timeout`, `@connection-timeout`, `@prompt`.
  - File composition: `import ./shared.http`, `run ./other.http`, `run #NamedRequest (@var=val, ...)`, in-place `@var = value`, and file-wide `={% ... %}` JS preludes.
  - Bodies & files: JSON/XML/form, `multipart/form-data` with `< ./file` parts, `< ./payload.json` & `<@ ./payload.json` (with variable substitution), and `>>` / `>>!` response output redirection.
- **Multi-Protocol Execution**
  - **HTTP/1.1 & HTTP/2** via `reqwest` (`rustls-tls`), automatic `Authorization: Basic user pass` Base64 encoding, configurable timeouts, redirects, and mTLS client certificates.
  - **GraphQL** (`GRAPHQL <url>` with query + JSON variables block).
  - **WebSocket** (`WEBSOCKET ws://...` with `===` message frames and `=== wait-for-server`).
- **Embedded JavaScript Engine (`boa_engine`)**
  - Pure-Rust ES2023 runtime (zero C/C++ build dependencies) for pre-request (`< {% ... %}` / `< pre.js`) and response handler (`> {% ... %}` / `> post.js`) scripts.
  - JetBrains-compatible APIs: `client.global` (`set`, `get`, `isEmpty`, `clear`, `clearAll`), `client.test`, `client.assert`, `client.log`, `client.exit`, `request.variables`, `request.environment`, `request.url`, `request.headers`, `request.body`, `response.status`, `response.body` (auto-parsed JSON), `response.headers.valueOf` / `valuesOf`, `response.contentType`, `jsonPath(obj, expr)`, `btoa`, `atob`, and `await sleep(ms)`.
- **Environments, Dynamic Variables & Security**
  - Auto-discovers `http-client.env.json` and `http-client.private.env.json` (with `"$shared"` inheritance and private-over-public precedence).
  - Dynamic built-ins: `$uuid`, `$random.uuid`, `$timestamp`, `$isoTimestamp`, `$randomInt`, `$random.integer(min,max)`, `$random.float(min,max)`, `$random.alphabetic(n)`, `$random.alphanumeric(n)`, `$random.hexadecimal(n)`, `$random.email`, `$env.VAR`, `$processEnv VAR`, `$projectRoot`, `$historyFolder`.
  - **OAuth 2.0 `Security.Auth`** (`Client Credentials` & `Password` grants) with `{{$auth.token("id")}}` / `{{$auth.idToken("id")}}` and automatic token caching.
  - **Secret Redaction by Default**: private env secrets and OAuth2 tokens are automatically masked in TUI views (toggle with `s`), CLI output/JSON reports/cURL exports (`--show-secrets` to opt in), and `.idea/httpRequests/http-requests-log.http` history logs.
  - **TLS Client Certificates**: supports PEM, DER, and passphrase-encrypted PKCS#8 PEM private keys (`SSLConfiguration` in `http-client.private.env.json`).
  - **JetBrains-Compatible Persistence**: `.idea/httpRequests/http-client.cookies` (300-cookie cap, `-1` expiry) and `http-requests-log.http` (last 50 requests), both written with `0600` owner-only permissions on Unix.
- **Bidirectional cURL Conversion**: `jbhttp from-curl` and `jbhttp to-curl`.
- **Interactive Ratatui TUI**: split-pane workspace with syntax-highlighted `.http` and JSON views, Source vs. Resolved preview, live environment & file switchers, non-blocking async execution, and `$EDITOR` integration.

---

## Installation

### From Source (Cargo)

Requires Rust 1.80+ (edition 2021).

```bash
git clone https://github.com/ichaida/jbhttp.git
cd jbhttp
cargo install --path .
```

Or build without installing:

```bash
cargo build --release
./target/release/jbhttp --help
```

---

## Quick Start

### 1. Launch the Interactive TUI

Running `jbhttp` with no subcommand (or `jbhttp tui [path]`) opens the Ratatui interface:

```bash
jbhttp tui examples/demo.http --env dev
```

#### TUI Keybindings

| Key | Action |
| --- | --- |
| `j` / `k` or `↑` / `↓` | Navigate requests or scroll active pane |
| `Tab` / `Shift+Tab` | Cycle focus (`Requests` → `Request` → `Response`) |
| `Enter` / `Space` | Run selected request (async, non-blocking) |
| `R` | Run all requests in file sequentially (preserving `client.global`) |
| `1`–`5` or `[` / `]` | Switch response tabs (`Body`, `Headers`, `Tests & Logs`, `Variables`, `Cookies`) |
| `v` | Toggle Request **Source** vs. **Resolved** preview |
| `s` | Toggle revealing/masking private secrets |
| `e` | Switch active environment (`http-client.env.json`) |
| `f` | Switch `.http` / `.rest` file in workspace |
| `c` | Open cURL export preview modal |
| `E` | Open active `.http` file in `$EDITOR` and auto-reload on exit |
| `r` | Reload active `.http` file from disk |
| `?` / `q` | Toggle help overlay / Quit |

---

### 2. CLI Usage

```bash
# Execute all requests in a file with an environment
jbhttp run examples/demo.http --env dev --log-level verbose

# Run a single named request with variable overrides and JUnit XML report for CI
jbhttp run api.http --env staging --name create-user --var region=eu-west --report junit

# Dry-run (evaluate pre-scripts & interpolate variables without sending traffic)
jbhttp run examples/demo.http --env dev --dry-run

# List requests in a .http file
jbhttp list examples/demo.http

# Validate syntax & detect unresolved {{variables}}
jbhttp validate examples/demo.http --env dev

# Convert cURL -> .http
jbhttp from-curl 'curl -X POST https://api.example.com/items -H "Accept: application/json" -u user:pass -d "{\"ok\":true}"'

# Export a .http request -> cURL (secrets redacted by default; pass --show-secrets to include)
jbhttp to-curl examples/demo.http --name get-posts --env dev
```

---

## Example `.http` File

```http
@apiVersion = v1

### Authenticate and capture token
# @name login
POST {{baseUrl}}/login
Authorization: Basic {{username}} {{password}}

> {%
client.test("Login succeeded", () => {
    client.assert(response.status === 200, "Expected 200 OK");
});
const token = jsonPath(response.body, "$.token");
client.global.set("authToken", token);
%}

### Fetch user profile using captured global & dynamic UUID
# @name get-profile
# @timeout 15 s
# @no-redirect
GET {{baseUrl}}/v1/me
    ?include=roles
Authorization: Bearer {{authToken}}
X-Request-Id: {{$uuid}}
>> ./responses/profile.json

### GraphQL query
GRAPHQL {{baseUrl}}/graphql
Authorization: Bearer {{$auth.token("service-oauth")}}

query GetUser($id: ID!) {
  user(id: $id) { name email }
}

{
  "id": "42"
}

### WebSocket interaction
WEBSOCKET ws://localhost:8080/ws

{"type": "ping"}
===
=== wait-for-server
```

---

## Private Secrets & Security Model

`jbhttp` follows JetBrains' two-file environment convention so secrets never belong in version control:

- **`http-client.env.json`** (committed): shared hosts, public client IDs, non-sensitive defaults.
- **`http-client.private.env.json`** (git-ignored): API keys, passwords, OAuth2 client secrets, and `SSLConfiguration`.

Example `http-client.private.env.json`:

```json
{
  "$shared": {
    "SSLConfiguration": {
      "verifyHostCertificate": true,
      "clientCertificate": { "path": "./certs/client.pem", "format": "PEM" },
      "clientCertificateKey": { "path": "./certs/client-encrypted.key", "format": "PEM" },
      "hasCertificatePassphrase": true
    }
  },
  "prod": {
    "apiKey": "{{$env.PROD_API_KEY}}",
    "Security": {
      "Auth": {
        "service-oauth": {
          "Client Secret": "{{$env.OAUTH_CLIENT_SECRET}}"
        }
      }
    }
  }
}
```

### Security Defaults

1. **Redaction everywhere by default**: values from `http-client.private.env.json`, private `Security.Auth` secrets, and acquired OAuth2 tokens (including when Base64-encoded inside `Authorization: Basic`) are masked as `***REDACTED***` / `••••••••` in:
   - `.idea/httpRequests/http-requests-log.http`
   - TUI **Variables**, **Resolved preview (`v`)**, and **cURL preview (`c`)** (press `s` to toggle)
   - CLI `run --log-level verbose`, `--report json`, and `to-curl` (pass `--show-secrets` to opt in)
2. **Restrictive file permissions**: `.idea/httpRequests/http-client.cookies` and `http-requests-log.http` are written with `0600` (owner read/write only) permissions on Unix.
3. **Encrypted client keys**: passphrase-protected PKCS#8 PEM keys are decrypted in memory using `JBHTTP_CERT_PASSPHRASE` (or `certificatePassphrase` in `SSLConfiguration`).
4. **Fail-closed explicit env files**: passing `--private-env-file` or `--env-file` for a missing path immediately returns an error rather than silently falling back.

---

## Using `jbhttp` as a Rust Library

```rust
use jbhttp::{parse_file, EnvStore, ExecutionOptions, ExecutionSession};
use std::path::Path;

#[tokio::main]
async fn main() -> jbhttp::Result<()> {
    let file = parse_file(Path::new("examples/demo.http"))?;
    let env_store = EnvStore::load(Path::new("examples"), None, None)?;

    let options = ExecutionOptions {
        env_name: Some("dev".into()),
        ..ExecutionOptions::default()
    };
    let mut session = ExecutionSession::new(options, env_store);

    for outcome in session.execute_file(&file, None, None).await? {
        println!("{}: ok={}", outcome.request_name, outcome.is_success());
    }
    Ok(())
}
```

---

## Architecture

```text
src/
├── lib.rs              # Public library API
├── main.rs             # Binary entrypoint
├── cli.rs              # Clap CLI commands, reporters (text / JSON / JUnit)
├── parser.rs           # .http / .rest parser
├── model.rs            # AST & execution outcome types
├── env.rs              # Public/private env loader, $shared, SSLConfiguration, Security.Auth
├── variables.rs        # Layered variable resolution & dynamic $variables
├── auth.rs             # OAuth 2.0 token acquisition & caching ($auth.token / $auth.idToken)
├── redact.rs           # Secret redaction & 0600 Unix file permissions
├── script.rs           # boa_engine JS runtime (client/request/response/jsonPath)
├── cookies.rs          # JetBrains-compatible cookie jar
├── history.rs          # Request history log & >> / >>! response redirection
├── curl.rs             # Bidirectional cURL <-> .http conversion
├── executor/           # Orchestrator + HTTP, GraphQL, and WebSocket transports
└── tui/                # Interactive Ratatui application, views, and syntax highlighter
```

---

## Development & Testing

```bash
cargo clippy --all-targets -- -D warnings
cargo test
```

All integration tests spin up local in-process HTTP, OAuth2, and WebSocket servers — no external internet access is required to run the full test suite.

---

## Contributing

Contributions, bug reports, and feature requests are welcome! Feel free to open an issue or submit a pull request.

## License

Licensed under the [MIT License](LICENSE).
