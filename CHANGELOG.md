# Changelog

All notable changes to `jbhttp` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-03

### Added
- **Core Rust Library (`jbhttp`)**:
  - Full `.http` / `.rest` parser supporting `###` separators, `#` / `//` comments, `@name`, `@no-redirect`, `@no-cookie-jar`, `@no-log`, `@no-auto-encoding`, `@timeout`, `@connection-timeout`, `@prompt`, in-place `@var = value`, `={% ... %}` preludes, `import` / `run #Req (@var=val)`, multi-line URLs, `< ./file`, `<@ ./file`, `>>` / `>>!`, `multipart/form-data`, `GRAPHQL`, and `WEBSOCKET` (`===` / `=== wait-for-server`).
  - Public & private environment loader (`http-client.env.json`, `http-client.private.env.json`) with `$shared` inheritance, `SSLConfiguration` (PEM, DER, passphrase-encrypted PKCS#8 PEM), and OAuth 2.0 `Security.Auth` (`Client Credentials` & `Password` grants) for `{{$auth.token("id")}}` / `{{$auth.idToken("id")}}`.
  - Dynamic built-in variables (`$uuid`, `$timestamp`, `$isoTimestamp`, `$randomInt`, `$random.*`, `$env.*`, `$processEnv`, `$projectRoot`, `$historyFolder`).
  - Embedded pure-Rust JavaScript engine (`boa_engine`) implementing `client.global`, `client.test`, `client.assert`, `client.log`, `client.exit`, `request`, `response`, `jsonPath`, `btoa`, `atob`, and `await sleep(ms)`.
  - JetBrains-compatible cookie jar (`http-client.cookies`, `0600` perms), redacted request history log (`http-requests-log.http`, `0600` perms), and bidirectional cURL conversion.
- **CLI & Ratatui TUI (`jbhttp`)**:
  - Subcommands: `tui`, `run` (text / JSON / JUnit XML reports, `--dry-run`, `--show-secrets`), `list`, `validate`, `from-curl`, `to-curl`.
  - Interactive Ratatui TUI with `.http`/JSON syntax highlighting, Source vs. Resolved preview, live environment & file pickers, secret masking toggle (`s`), and `$EDITOR` integration.
- **Native Desktop IDE (`desktop/`, Tauri v2)**:
  - JetBrains IntelliJ IDEA New UI–inspired Dark & Light desktop app with CodeMirror 6 `.http`/JSON editor, clickable green ▶ gutter run buttons, code folding (`###`, JS scripts, JSON/GraphQL blocks), context-aware autocomplete, `{{variable}}` hover tooltips, `Cmd/Ctrl+K` Command Palette, draggable overlay titlebar, and bottom **Services** tool window.
- **Distribution & CI**:
  - Composite GitHub Action (`action.yml`) with SHA-256 checksum verification.
  - Cross-platform Release workflow building CLI binaries (Linux, macOS, Windows) and Desktop installers (macOS `.dmg` ARM64/Intel, Windows `.msi`/NSIS `.exe`).
  - Homebrew Formula (`brew install ichaida/tap/jbhttp`) and macOS Cask (`brew install --cask ichaida/tap/jbhttp-desktop`).

[0.1.0]: https://github.com/ichaida/jbhttp/releases/tag/v0.1.0
