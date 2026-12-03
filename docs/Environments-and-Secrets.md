# Environments, Variables & Secrets

`jbhttp` follows JetBrains HTTP Client's two-file environment model so teams can commit shared configuration while keeping credentials out of Git.

## Environment Files

Starting from the active `.http` file's directory and walking up parent directories, `jbhttp` discovers:

1. **`http-client.env.json`** — Public/shared environments (safe to commit).
2. **`http-client.private.env.json`** — Private secrets & `SSLConfiguration` (git-ignored; overrides public keys).

You can also pass explicit paths with `--env-file` and `--private-env-file` / `-p`. Explicit paths fail closed with an error if the file does not exist.

### `$shared` Inheritance

Both public and private env files support a `"$shared"` section whose variables (and `SSLConfiguration` / `Security.Auth`) are inherited by every environment and overridden by environment-specific entries:

```json
{
  "$shared": {
    "apiVersion": "v2"
  },
  "dev": {
    "baseUrl": "http://localhost:8080"
  },
  "prod": {
    "baseUrl": "https://api.example.com"
  }
}
```

## Variable Precedence (Highest → Lowest)

1. `run #Request (@var=val)` overrides
2. Per-request script variables (`request.variables.set(...)`)
3. Session globals (`client.global.set(...)`)
4. CLI flags (`--var KEY=VALUE`)
5. Request-section `@var = value`
6. File-level `@var = value`
7. `http-client.private.env.json` (active env → `$shared`)
8. `http-client.env.json` (active env → `$shared`)
9. Dynamic built-in variables (`$uuid`, `$env.NAME`, etc.)

Nested interpolation (e.g. `"auth": "Bearer {{$env.MY_TOKEN}}"`) is resolved recursively up to 8 passes.

## Dynamic Built-in Variables

| Variable | Output |
| --- | --- |
| `{{$uuid}}` / `{{$random.uuid}}` | Random UUID v4 |
| `{{$timestamp}}` | Current Unix timestamp (seconds) |
| `{{$isoTimestamp}}` | Current ISO-8601 UTC timestamp |
| `{{$randomInt}}` / `{{$random.integer}}` | Random integer `0..=1000` |
| `{{$random.integer(min, max)}}` | Random integer in `[min, max]` |
| `{{$random.float(min, max)}}` | Random float in `[min, max]` |
| `{{$random.alphabetic(n)}}` | Random alphabetic string of length `n` |
| `{{$random.alphanumeric(n)}}` | Random alphanumeric string of length `n` |
| `{{$random.hexadecimal(n)}}` | Random lowercase hex string of length `n` |
| `{{$random.email}}` | Random `@example.com` address |
| `{{$env.VAR}}` / `{{$processEnv VAR}}` | Value of OS environment variable `VAR` |
| `{{$projectRoot}}` | Workspace root path |
| `{{$historyFolder}}` | `<projectRoot>/.idea/httpRequests` |

## OAuth 2.0 (`Security.Auth`)

Define OAuth 2.0 profiles under `Security.Auth.<id>` across public + private env files (`Token URL` & `Client ID` in `http-client.env.json`, `Client Secret` or `Password` in `http-client.private.env.json`):

```json
{
  "staging": {
    "Security": {
      "Auth": {
        "svc-oauth": {
          "Type": "OAuth2",
          "Grant Type": "Client Credentials",
          "Token URL": "https://auth.example.com/oauth/token",
          "Client ID": "my-service",
          "Scope": "read:orders",
          "Client Credentials": "in body"
        }
      }
    }
  }
}
```

Use `{{$auth.token("svc-oauth")}}` or `{{$auth.idToken("svc-oauth")}}` in any header, URL, or body. Tokens are cached in memory until expiry and automatically added to the secret redaction list.

Supported grants: **`Client Credentials`** and **`Password`** (`Client Credentials` supports `"in body"` and `"basic"`).

## TLS / mTLS (`SSLConfiguration`)

Configured inside `http-client.private.env.json` (paths resolve relative to `http-client.private.env.json`):

```json
{
  "prod": {
    "SSLConfiguration": {
      "verifyHostCertificate": true,
      "clientCertificate": { "path": "./certs/client.pem", "format": "PEM" },
      "clientCertificateKey": { "path": "./certs/client-encrypted.key", "format": "PEM" },
      "hasCertificatePassphrase": true
    }
  }
}
```

- Supports **PEM**, **DER** (auto-converted to PEM), and **passphrase-encrypted PKCS#8 PEM** keys (decrypted in memory using `JBHTTP_CERT_PASSPHRASE` or `certificatePassphrase`).
- For `.p12` / PKCS#12 bundles, convert first with `openssl pkcs12 -in client.p12 -out client.pem -nodes`.

## Automatic Secret Redaction

All values from `http-client.private.env.json`, private `Security.Auth` secrets, and acquired OAuth 2.0 tokens (including Base64-encoded `Authorization: Basic` values containing a secret) are automatically redacted in:

- `.idea/httpRequests/http-requests-log.http` (written with `0600` permissions on Unix)
- CLI `run --log-level verbose`, `--report json`, and `to-curl` (opt in via `--show-secrets`)
- Ratatui TUI **Variables**, **Resolved Preview**, and **cURL Preview** (toggle with `s`)
- Desktop IDE **Variables**, **`{{var}}` hover tooltips**, **Resolved Preview**, and **cURL Export** (toggle via toolbar eye icon)
