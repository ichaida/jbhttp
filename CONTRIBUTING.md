# Contributing to `jbhttp`

Thanks for your interest in contributing to `jbhttp`! Whether you're reporting a bug, improving documentation, adding a parser edge case, or refining the TUI/Desktop IDE, every contribution is welcome.

## Development Setup

### Prerequisites
- **Rust** 1.80+ (edition 2021) with `clippy` and `rustfmt`
- **Node.js** 20+ and **pnpm** 10+ (only required if working on `desktop/`)
- **Linux desktop deps** (Ubuntu/Debian, only for `desktop/`):
  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf
  ```

### Running Checks Locally

Before opening a pull request, please verify:

```bash
# 1. Core library (lean build without CLI/TUI deps)
cargo check --no-default-features

# 2. Full Rust lint & test suite (uses local in-process HTTP/OAuth2/WebSocket servers)
cargo clippy --all-targets -- -D warnings
cargo test

# 3. Desktop app (if you modified desktop/)
cd desktop
pnpm install
pnpm build
cargo clippy --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Project Structure

- `src/` — Reusable Rust core library (`parser`, `env`, `variables`, `auth`, `redact`, `script`, `cookies`, `history`, `curl`, `executor/`, `workspace`), plus feature-gated `cli` and `tui` modules.
- `desktop/src/` — React 19 + TypeScript + Tailwind CSS v4 + CodeMirror 6 frontend styled after the JetBrains IntelliJ IDEA New UI.
- `desktop/src-tauri/` — Tauri v2 backend depending on `jbhttp` with `default-features = false`.
- `tests/` — Unit, integration, cURL, and Ratatui `TestBackend` tests.
- `docs/` — Reference documentation & Wiki pages.

## Conventions

- **Commits**: We follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat(parser): ...`, `fix(desktop): ...`, `docs: ...`, `test: ...`).
- **Tests**: Bug fixes and parser/executor/script additions should include a regression test. All tests must pass offline without calling external APIs.
- **Security**: Never log or persist values from `http-client.private.env.json` or acquired OAuth2 tokens without routing them through `jbhttp::redact`.

## Pull Request Process

1. Fork the repository and create a topic branch off `main`.
2. Make focused, logical commits.
3. Ensure `cargo clippy --all-targets -- -D warnings` and `cargo test` pass cleanly.
4. Open a Pull Request using the PR template and describe the problem, solution, and verification steps.
