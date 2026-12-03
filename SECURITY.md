# Security Policy

## Supported Versions

| Version | Supported |
| --- | --- |
| `0.1.x` / `main` | Yes |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities (such as secret leakage, path traversal, or arbitrary code execution bugs).

Instead, report vulnerabilities privately via **[GitHub Security Advisories](https://github.com/ichaida/jbhttp/security/advisories/new)** on `ichaida/jbhttp`.

Please include:
- A clear description of the issue and affected component (`core`, `cli`, `tui`, `desktop`, or `action.yml`).
- Minimal reproduction steps (`.http` file, env config, or command).
- Expected vs. actual behavior.

You can expect an initial acknowledgement within 72 hours.

## Security Design Notes

- **Secret Redaction by Default**: Values from `http-client.private.env.json`, private `Security.Auth` secrets, and acquired OAuth2 tokens are redacted across history logs (`.idea/httpRequests/http-requests-log.http`), CLI output/JSON reports/cURL exports (unless `--show-secrets` is explicitly passed), TUI views (toggle with `s`), and Desktop IDE views (toggle via the toolbar eye button).
- **Restrictive File Permissions**: Cookie jars and request history logs are written with `0600` (owner read/write only) permissions on Unix systems.
- **Desktop Workspace Sandboxing**: Tauri v2 file commands canonicalize and verify all file paths stay inside the opened workspace root.
- **Embedded JavaScript Sandbox**: Pre-request and response handler scripts run inside a pure-Rust `boa_engine` instance with only the explicit JetBrains `client`/`request`/`response` bridge exposed (no Node.js filesystem or child-process globals).
- **Release Integrity**: Every official GitHub Release ships a `checksums.txt` SHA-256 manifest, verified automatically by `action.yml` and the Homebrew Formula/Cask.
