# Migration Guide

## From IntelliJ IDEA / JetBrains HTTP Client

No conversion is required — point `jbhttp` directly at your existing `.http` / `.rest` files and `http-client.env.json` / `http-client.private.env.json` files:

```bash
# Run your existing IntelliJ HTTP files in the terminal
jbhttp run path/to/requests.http --env dev

# Or open the folder in the Desktop IDE / Ratatui TUI
jbhttp tui path/to/project --env dev
```

### Compatibility Summary

| JetBrains Feature | Status in `jbhttp` |
| --- | --- |
| `.http` / `.rest` requests, `###`, `# @name`, `@no-redirect`, `@no-cookie-jar`, `@no-log`, `@timeout` | Supported |
| `http-client.env.json`, `http-client.private.env.json`, `$shared` | Supported |
| Pre-request `< {% ... %}` & response handler `> {% ... %}` JS scripts + external `.js` files | Supported (`boa_engine`) |
| `client.global`, `client.test`, `client.assert`, `client.log`, `client.exit`, `jsonPath` | Supported |
| `GRAPHQL` & `WEBSOCKET` (`===`, `=== wait-for-server`) | Supported |
| `import` & `run #ReqName (@var=val)` | Supported |
| `Security.Auth` OAuth 2.0 (`Client Credentials` & `Password`) | Supported |
| `SSLConfiguration` (PEM, DER, encrypted PKCS#8 PEM) | Supported (convert `.p12` to PEM) |
| `GRPC` requests | Planned |

## From cURL

Convert any cURL command into a clean `.http` request via CLI or inside the Desktop IDE's **cURL** modal:

```bash
jbhttp from-curl 'curl -X POST https://api.example.com/users \
  -H "Accept: application/json" \
  -u admin:secret \
  -d "{\"name\":\"Ada\"}"' >> requests.http
```

You can also export any `.http` request back to `curl` at any time (with private secrets redacted by default):

```bash
jbhttp to-curl requests.http --name create-user --env dev
```

## From Postman / Insomnia

Export individual requests as cURL from Postman/Insomnia and pipe them through `jbhttp from-curl`, or translate collections into version-controlled `.http` files paired with `http-client.env.json` so your entire team can review API tests directly in Git pull requests.
