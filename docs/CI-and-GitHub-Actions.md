# CI & GitHub Actions Guide

`jbhttp` ships a composite GitHub Action (`action.yml`) that downloads a SHA-256-verified prebuilt binary in ~2 seconds and runs your `.http` suites in CI with JUnit or JSON reporting.

## Quick Setup: Run `.http` Tests in CI

```yaml
name: API Integration Tests

on: [push, pull_request]

jobs:
  api-tests:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Run JetBrains HTTP Client tests
        uses: ichaida/jbhttp@v0.1.0
        with:
          files: "tests/api/*.http"
          env: staging
          log-level: headers
          report: junit
          report-file: reports/jbhttp-junit.xml
        env:
          STAGING_API_KEY: ${{ secrets.STAGING_API_KEY }}

      - name: Publish JUnit Test Report
        if: always()
        uses: mikepenz/action-junit-report@v5
        with:
          report_paths: reports/jbhttp-junit.xml
```

Inside your `.http` file or `http-client.env.json`, reference the secret as `{{$env.STAGING_API_KEY}}`.

## Setup-Only Mode (Custom CLI Commands)

Omit `files` to install `jbhttp` onto `PATH` and run arbitrary commands in subsequent steps:

```yaml
- uses: ichaida/jbhttp@v0.1.0
  with:
    version: "v0.1.0"

- run: |
    jbhttp validate api/*.http --env staging
    jbhttp run api/auth.http api/orders.http --env staging --var region=eu-west --no-history
```

## Action Inputs

| Input | Default | Description |
| --- | --- | --- |
| `version` | `latest` | Release tag (`v0.1.0`) or `latest` |
| `files` | `""` | Space- or newline-separated `.http`/`.rest` files or globs |
| `env` | `""` | Environment name (`--env`) |
| `env-file` | `""` | Explicit public environment JSON path |
| `private-env-file` | `""` | Explicit private environment JSON path |
| `name` | `""` | Run only the named request (`--name`) |
| `index` | `""` | Run only the 1-based request index (`--index`) |
| `vars` | `""` | Newline-separated `KEY=VALUE` overrides |
| `log-level` | `basic` | `basic`, `headers`, or `verbose` |
| `timeout` | `60` | Default read timeout in seconds |
| `insecure` | `false` | Allow self-signed TLS certs (`--insecure`) |
| `dry-run` | `false` | Interpolate & run pre-scripts without network calls |
| `no-cookies` | `false` | Disable cookie jar |
| `no-history` | `true` | Disable writing `.idea/httpRequests/http-requests-log.http` |
| `report` | `""` | `json` or `junit` |
| `report-file` | `""` | Output path for the generated report |
| `github-token` | `${{ github.token }}` | Token for GitHub Releases API lookup |

## Exit Codes

`jbhttp run` exits `0` when all requests succeed and every `client.test(...)` assertion passes, and exits `1` if any request errors or any assertion fails.
