import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import type { VariableRowDto } from "../lib/types";

const DYNAMIC_VARIABLES: Completion[] = [
  { label: "$uuid", type: "variable", detail: "Random UUID v4" },
  { label: "$random.uuid", type: "variable", detail: "Random UUID v4" },
  { label: "$timestamp", type: "variable", detail: "Current Unix epoch (seconds)" },
  { label: "$isoTimestamp", type: "variable", detail: "Current ISO-8601 UTC timestamp" },
  { label: "$randomInt", type: "variable", detail: "Random integer 0..1000" },
  { label: "$random.integer(0, 100)", type: "function", detail: "Random integer in range" },
  { label: "$random.float(0, 100)", type: "function", detail: "Random float in range" },
  { label: "$random.alphabetic(10)", type: "function", detail: "Random alphabetic string" },
  { label: "$random.alphanumeric(12)", type: "function", detail: "Random alphanumeric string" },
  { label: "$random.hexadecimal(16)", type: "function", detail: "Random hex string" },
  { label: "$random.email", type: "variable", detail: "Random email address" },
  { label: "$env.", type: "variable", detail: "OS environment variable" },
  { label: "$auth.token(\"\")", type: "function", detail: "OAuth2 access token from Security.Auth" },
  { label: "$auth.idToken(\"\")", type: "function", detail: "OAuth2 ID token from Security.Auth" },
  { label: "$projectRoot", type: "variable", detail: "Workspace root path" },
  { label: "$historyFolder", type: "variable", detail: ".idea/httpRequests path" },
];

const DIRECTIVES: Completion[] = [
  { label: "@name ", type: "keyword", detail: "Assign request name for run #Name" },
  { label: "@no-redirect", type: "keyword", detail: "Do not follow 3xx redirects" },
  { label: "@no-cookie-jar", type: "keyword", detail: "Skip reading/saving cookies" },
  { label: "@no-log", type: "keyword", detail: "Do not log request to history" },
  { label: "@no-auto-encoding", type: "keyword", detail: "Send query/URL without auto-encoding" },
  { label: "@timeout 30 s", type: "keyword", detail: "Packet read timeout (ms|s|m)" },
  { label: "@connection-timeout 10 s", type: "keyword", detail: "Connection timeout (ms|s|m)" },
  { label: "@prompt ", type: "keyword", detail: "Prompt variable description" },
];

const METHODS: Completion[] = [
  { label: "GET ", type: "keyword", detail: "HTTP GET" },
  { label: "POST ", type: "keyword", detail: "HTTP POST" },
  { label: "PUT ", type: "keyword", detail: "HTTP PUT" },
  { label: "PATCH ", type: "keyword", detail: "HTTP PATCH" },
  { label: "DELETE ", type: "keyword", detail: "HTTP DELETE" },
  { label: "HEAD ", type: "keyword", detail: "HTTP HEAD" },
  { label: "OPTIONS ", type: "keyword", detail: "HTTP OPTIONS" },
  { label: "GRAPHQL ", type: "keyword", detail: "GraphQL query/mutation" },
  { label: "WEBSOCKET ", type: "keyword", detail: "WebSocket session" },
];

const COMMON_HEADERS: Completion[] = [
  { label: "Accept: application/json", type: "property", detail: "Header" },
  { label: "Authorization: Bearer ", type: "property", detail: "Header" },
  { label: "Authorization: Basic ", type: "property", detail: "Header (auto-encoded)" },
  { label: "Content-Type: application/json", type: "property", detail: "Header" },
  { label: "Content-Type: application/x-www-form-urlencoded", type: "property", detail: "Header" },
  { label: "Content-Type: multipart/form-data; boundary=WebAppBoundary", type: "property", detail: "Header" },
  { label: "Cache-Control: no-cache", type: "property", detail: "Header" },
  { label: "Cookie: ", type: "property", detail: "Header" },
  { label: "User-Agent: jbhttp/0.1", type: "property", detail: "Header" },
  { label: "X-Request-Id: {{$uuid}}", type: "property", detail: "Header" },
];

export function createHttpAutocomplete(getVariables: () => VariableRowDto[]) {
  const source = (ctx: CompletionContext): CompletionResult | null => {
    const line = ctx.state.doc.lineAt(ctx.pos);
    const before = line.text.slice(0, ctx.pos - line.from);

    // 1. Inside `{{...` variable placeholder
    const varMatch = /\{\{([^{}\s]*)$/.exec(before);
    if (varMatch) {
      const from = ctx.pos - varMatch[1].length;
      const envCompletions: Completion[] = getVariables().map((v) => ({
        label: v.name,
        type: "variable",
        detail: `${v.source}${v.isSecret ? " (secret)" : ""}`,
        info: v.isSecret ? "Secret value from http-client.private.env.json" : `= ${v.value}`,
      }));

      return {
        from,
        options: [...envCompletions, ...DYNAMIC_VARIABLES],
        validFor: /^[a-zA-Z0-9_.$()-]*$/,
      };
    }

    // 2. JetBrains comment directive `# @...` or `// @...`
    const dirMatch = /^(?:#|\/\/)\s*(@[a-zA-Z-]*)$/.exec(before);
    if (dirMatch) {
      return {
        from: ctx.pos - dirMatch[1].length,
        options: DIRECTIVES,
        validFor: /^@[a-zA-Z-]*$/,
      };
    }

    // 3. Start of line: HTTP methods or common headers
    if (!ctx.explicit && before.length < 2) return null;
    const solWord = /^([A-Za-z][A-Za-z0-9-]*)$/.exec(before);
    if (solWord) {
      return {
        from: line.from,
        options: [...METHODS, ...COMMON_HEADERS],
        validFor: /^[A-Za-z0-9-]*$/,
      };
    }

    return null;
  };

  return autocompletion({
    override: [source],
    activateOnTyping: true,
    maxRenderedOptions: 20,
  });
}
