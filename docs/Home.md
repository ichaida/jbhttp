# `jbhttp` Documentation

Welcome to the **`jbhttp`** documentation — the standalone Rust implementation of the JetBrains HTTP Client (CLI, Ratatui TUI, Tauri v2 Desktop IDE, and Rust library).

## Reference Guides

- **[HTTP File Syntax Reference](HTTP-File-Syntax.md)** — `.http`/`.rest` grammar, directives, multi-line URLs, file bodies, multipart, GraphQL, WebSocket, and `import`/`run` composition.
- **[JavaScript Scripting API](Scripting-API.md)** — Pre-request (`< {% ... %}`) and response handler (`> {% ... %}`) scripts using `client`, `request`, `response`, `jsonPath`, and `sleep`.
- **[Environments, Variables & Secrets](Environments-and-Secrets.md)** — `http-client.env.json`, `http-client.private.env.json`, `$shared`, dynamic `$` variables, OAuth 2.0 `Security.Auth`, mTLS `SSLConfiguration`, and redaction defaults.
- **[CI & GitHub Actions](CI-and-GitHub-Actions.md)** — Running `.http` suites in CI with `ichaida/jbhttp`, JUnit XML reports, and secret injection.
- **[Migration Guide](Migration-Guide.md)** — Switching from IntelliJ IDEA HTTP Client, cURL, or Postman with zero lock-in.

## Interfaces at a Glance

| Interface | Best For | Entry Point |
| --- | --- | --- |
| **Desktop IDE (Tauri v2)** | Daily interactive API development with JetBrains New UI feel | `brew install --cask ichaida/tap/jbhttp-desktop` or [Releases](https://github.com/ichaida/jbhttp/releases) |
| **Ratatui TUI** | Fast keyboard-driven terminal workflows & SSH sessions | `jbhttp` or `jbhttp tui [file]` |
| **CLI Runner** | CI/CD pipelines, shell scripts, JUnit/JSON reporting, cURL conversion | `jbhttp run`, `list`, `validate`, `from-curl`, `to-curl` |
| **Rust Library** | Embedding `.http` parsing & execution in Rust tools | `jbhttp = { git = "https://github.com/ichaida/jbhttp", default-features = false }` |
