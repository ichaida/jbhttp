<p align="center">
  <img src="desktop/src-tauri/icons/app-icon.svg" alt="jbhttp logo" width="88" height="88" />
</p>

<h1 align="center">jbhttp</h1>

<p align="center">
  <strong>The JetBrains HTTP Client format — without the JVM and without the IDE.</strong><br/>
  Standalone Rust CLI runner, interactive Ratatui TUI, Tauri v2 JetBrains-style Desktop IDE, and reusable Rust library.
</p>

<p align="center">
  <a href="https://github.com/ichaida/jbhttp/actions/workflows/ci.yml"><img src="https://github.com/ichaida/jbhttp/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/ichaida/jbhttp/releases/latest"><img src="https://img.shields.io/github/v/release/ichaida/jbhttp?color=3574F0" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-34D399.svg" alt="License: MIT" /></a>
  <a href="https://github.com/ichaida/jbhttp/discussions"><img src="https://img.shields.io/badge/Discussions-Ask%20a%20Question-8B5CF6" alt="GitHub Discussions" /></a>
</p>

Point `jbhttp` at your existing `.http` / `.rest` files and `http-client.env.json` environments — same syntax, same pre-request & response handler JS scripts, same cookie/history conventions — anywhere: in your terminal, in GitHub Actions CI, or in a lightweight native desktop app.

> **Documentation:** [Home](docs/Home.md) · [HTTP File Syntax](docs/HTTP-File-Syntax.md) · [Scripting API](docs/Scripting-API.md) · [Environments & Secrets](docs/Environments-and-Secrets.md) · [CI & GitHub Actions](docs/CI-and-GitHub-Actions.md) · [Migration Guide](docs/Migration-Guide.md)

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
- **Native Desktop IDE (Tauri v2)**: JetBrains IntelliJ IDEA New UI–inspired desktop app (`desktop/`) directly powered by the `jbhttp` core crate:
  - **CodeMirror 6 `.http` & JSON Editor**: syntax highlighting, clickable green **▶** gutter run buttons beside every request, **code folding** (`###` request sections, `< {% ... %}` / `> {% ... %}` JS blocks, JSON/GraphQL `{}`/`[]` bodies, multipart parts, and `.env.json` blocks) with Collapse/Expand All, **context-aware autocomplete** (`{{variables}}`, `$dynamic` built-ins, `# @directives`, HTTP methods, headers), **`{{variable}}` hover tooltips**, bracket matching/auto-closing, and JetBrains-styled `Cmd/Ctrl+F` Find & Replace.
  - **IDE Shell & Tool Windows**: draggable overlay titlebar (double-click to maximize), **`Cmd/Ctrl+K` Search Everywhere / Command Palette**, collapsible **Project & Requests Structure** sidebar, multi-tab editor with live `Resolved Preview`, **cURL Import/Export** modal, and resizable bottom **Services** tool window (filterable run history + Response with inline search & Pretty/Raw toggle, Headers, Tests & Logs, Variables, Cookies, and cURL tabs).
  - **Themes & Security**: JetBrains New UI Dark & Light themes, workspace path-traversal sandboxing, and private secret masking by default across Variables, Hover Tooltips, Resolved Preview, and cURL Export.

---

## Installation

### Homebrew (macOS & Linux)

Install the CLI + TUI:

```bash
brew install ichaida/tap/jbhttp
```

Install the macOS Desktop IDE (Apple Silicon & Intel):

```bash
brew install --cask ichaida/tap/jbhttp-desktop
```

> **macOS Gatekeeper note:** Prebuilt `.dmg` releases are currently unsigned (no Apple Developer ID certificate yet). On first launch, right-click `jbhttp.app` → **Open**, or run `xattr -cr /Applications/jbhttp.app`.

Or download prebuilt **CLI archives** (macOS, Linux, Windows) and **Desktop installers** (macOS `.dmg`, Windows `.msi` / `-setup.exe`) directly from [GitHub Releases](https://github.com/ichaida/jbhttp/releases).

Maintainers can bootstrap or update the tap repository with:

```bash
./packaging/homebrew/setup-tap.sh --tag v0.1.0
```

Or test a local source build via Homebrew before tagging a release:

```bash
./packaging/homebrew/install-local.sh
```

### GitHub Actions (CI)

Use the composite action (`action.yml`) directly in any GitHub Actions workflow — it downloads the prebuilt release binary for Linux/macOS/Windows, verifies its SHA-256 checksum, adds `jbhttp` to `PATH`, and optionally runs your `.http` test suite with JUnit/JSON reporting:

```yaml
- uses: actions/checkout@v4

- name: Run API tests with jbhttp
  uses: ichaida/jbhttp@v0.1.0
  with:
    files: "examples/demo.http"
    env: dev
    log-level: headers
    report: junit
    report-file: jbhttp-results.xml
  env:
    API_KEY: ${{ secrets.API_KEY }} # available via {{$env.API_KEY}}
```

Or use it in **setup-only mode** (omit `files`) to run custom commands in subsequent steps:

```yaml
- uses: ichaida/jbhttp@v0.1.0
  with:
    version: "latest"

- run: |
    jbhttp validate api.http --env staging
    jbhttp run api.http --env staging --no-history
```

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

### 1. Launch the Desktop IDE (Tauri v2)

Requires Node.js 20+, `pnpm`, and Rust.

```bash
cd desktop
pnpm install
pnpm tauri dev
```

To build a release desktop binary/bundle:

```bash
cd desktop
pnpm tauri build
```

Desktop highlights:
- Click the green **▶** gutter button next to any request (or press `Cmd/Ctrl + Enter`) to run it immediately, or press `Cmd/Ctrl + Shift + Enter` to run all requests sequentially.
- Hover over any `{{variable}}` to inspect its source (`env`, `private-env`, `file`, `client.global`) and value, or type `{{` / `# @` for live JetBrains autocomplete.
- Collapse or expand individual `###` requests, JS script blocks, or JSON bodies from the fold gutter (or use the **Collapse All / Expand All** toolbar buttons).
- Search inside JSON/text responses, switch **Pretty / Raw**, filter past runs in **Services**, and toggle **Resolved Preview**, **cURL Import/Export**, **Dark/Light themes**, and **Private Secret Masking** from the toolbar.

#### Desktop IDE Shortcuts

| Shortcut | Action |
| --- | --- |
| `Cmd/Ctrl + Enter` | Run request at cursor |
| `Cmd/Ctrl + Shift + Enter` | Run all requests in active `.http` file |
| `Cmd/Ctrl + S` | Save active file (saving `*.env.json` reloads environments) |
| `Cmd/Ctrl + K` | Open **Search Everywhere / Command Palette** (requests, files, envs, actions) |
| `Cmd/Ctrl + F` | Find & Replace in editor |
| `Cmd/Ctrl + B` | Toggle Project / Structure sidebar |
| `Cmd/Ctrl + J` | Toggle bottom Services tool window |
| `Cmd/Ctrl + Shift + [` / `]` | Fold / unfold block at cursor |

### 2. Launch the Interactive TUI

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

### 3. CLI Usage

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
   - Desktop IDE **Variables**, **`{{variable}}` hover tooltips**, **Resolved Preview**, and **cURL Export** (toggle via the eye button in the top toolbar)
   - TUI **Variables**, **Resolved preview (`v`)**, and **cURL preview (`c`)** (press `s` to toggle)
   - CLI `run --log-level verbose`, `--report json`, and `to-curl` (pass `--show-secrets` to opt in)
2. **Restrictive file permissions**: `.idea/httpRequests/http-client.cookies` and `http-requests-log.http` are written with `0600` (owner read/write only) permissions on Unix.
3. **Encrypted client keys**: passphrase-protected PKCS#8 PEM keys are decrypted in memory using `JBHTTP_CERT_PASSPHRASE` (or `certificatePassphrase` in `SSLConfiguration`).
4. **Workspace path sandboxing (Desktop)**: Tauri file commands canonicalize and verify all paths stay inside the opened workspace folder, blocking path traversal.
5. **Fail-closed explicit env files**: passing `--private-env-file` or `--env-file` for a missing path immediately returns an error rather than silently falling back.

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
├── lib.rs              # Public library API (cli & tui feature-gated)
├── main.rs             # Binary entrypoint
├── workspace.rs        # Shared .http/env file discovery & resolved request formatter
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

desktop/                # Tauri v2 + React + CodeMirror 6 JetBrains-style Desktop App
├── src/
│   ├── editor/         # HttpEditor, .http syntax highlighter, run gutter ▶, folding, autocomplete, hover tooltips
│   ├── components/     # TopToolbar, ProjectSidebar, EditorToolbar, ServicesPanel, ResponseViewer, CurlModal, CommandPalette, StatusBar
│   └── styles/         # JetBrains New UI Dark & Light theme tokens
└── src-tauri/          # Tauri v2 Rust backend reusing jbhttp (default-features = false)

action.yml              # Composite GitHub Action for installing & running jbhttp in CI
.github/workflows/      # CI checks (ci.yml) and cross-platform Release + Homebrew publisher (release.yml)
packaging/homebrew/     # Homebrew formula template, release formula generator, and tap setup scripts
```

---

## Development, Testing & Releasing

```bash
# Core library, CLI & Ratatui TUI
cargo check --no-default-features
cargo clippy --all-targets -- -D warnings
cargo test

# Desktop app (frontend + Tauri v2 Rust backend)
cd desktop
pnpm install
pnpm build
cargo clippy --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

All integration tests spin up local in-process HTTP, OAuth2, and WebSocket servers — no external internet access is required to run the full test suite.

### Cutting a Release

Tagging a version (e.g., `git tag v0.1.0 && git push origin v0.1.0`) triggers `.github/workflows/release.yml` to build and publish:
- **CLI + TUI binaries**: Linux (`x86_64`, `aarch64`), macOS (`arm64`, `x86_64`), and Windows (`x86_64`)
- **Desktop IDE installers (Tauri v2)**: macOS Apple Silicon & Intel (`.dmg`) and Windows `x64` (`.msi` and NSIS `-setup.exe`)
- **Verification & Homebrew**: `checksums.txt` (SHA-256 for all assets), `jbhttp.rb` (Homebrew Formula), and `jbhttp-desktop.rb` (Homebrew Cask) — automatically pushed to `ichaida/homebrew-tap` when `HOMEBREW_TAP_TOKEN` is configured.

---

## Documentation & Community

- **Reference Docs**: Browse the full guides under [`docs/`](docs/Home.md) — [HTTP Syntax](docs/HTTP-File-Syntax.md), [JS Scripting API](docs/Scripting-API.md), [Environments & Secrets](docs/Environments-and-Secrets.md), [CI & GitHub Actions](docs/CI-and-GitHub-Actions.md), and [Migration Guide](docs/Migration-Guide.md).
- **Screenshots & Demos**: See [`docs/media/README.md`](docs/media/README.md) for the media guide.
- **Discussions**: Ask questions or share `.http` workflows in [GitHub Discussions](https://github.com/ichaida/jbhttp/discussions).
- **Changelog**: See [CHANGELOG.md](CHANGELOG.md).
- **Security**: See [SECURITY.md](SECURITY.md) for our vulnerability disclosure process and security architecture.
- **Contributing**: Contributions, bug reports, and feature requests are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under the [MIT License](LICENSE).
