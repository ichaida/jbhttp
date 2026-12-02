import { StreamLanguage, type StringStream, HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags } from "@lezer/highlight";

interface HttpParserState {
  inScript: boolean;
  inBody: boolean;
  seenRequestLine: boolean;
}

const HTTP_METHODS = /^(GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS|TRACE|CONNECT|GRAPHQL|WEBSOCKET|PURGE|PROPFIND|MKCOL)\b/;

export const httpLanguage = StreamLanguage.define<HttpParserState>({
  startState(): HttpParserState {
    return { inScript: false, inBody: false, seenRequestLine: false };
  },

  blankLine(state) {
    if (!state.inScript && state.seenRequestLine) {
      state.inBody = true;
    }
  },

  token(stream: StringStream, state: HttpParserState): string | null {
    // Handle {{variable}} placeholders anywhere
    if (stream.match(/^\{\{[^{}]+\}\}/)) {
      return "variableName.special";
    }

    if (stream.sol()) {
      // Request separator ###
      if (!state.inScript && stream.match(/^###.*$/)) {
        state.inBody = false;
        state.seenRequestLine = false;
        return "heading";
      }

      // Script block open: < {%, > {%, ={%
      if (!state.inScript && stream.match(/^(<|>) \{%|=\{%/)) {
        state.inScript = true;
        return "meta";
      }

      // Script block close
      if (state.inScript && stream.match(/^.*%\}/)) {
        state.inScript = false;
        return "meta";
      }

      if (state.inScript) {
        if (stream.match(/\/\/.*$/)) return "comment";
        if (stream.match(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/)) return "string";
        if (stream.match(/\b(const|let|var|function|return|if|else|await|async|true|false|null)\b/)) {
          return "keyword";
        }
        if (stream.match(/\b(client|request|response|jsonPath|console|sleep)\b/)) {
          return "propertyName";
        }
        stream.next();
        return null;
      }

      // WebSocket delimiters
      if (stream.match(/^===( wait-for-server)?\s*$/)) {
        return "heading";
      }

      // Output redirection >> or >>!
      if (stream.match(/^>>!?\s*/)) {
        return "meta";
      }

      // Input file body < ./file or <@ ./file
      if (stream.match(/^<@?\s+/)) {
        return "meta";
      }

      // Comments and @directives
      if (!state.inBody && (stream.peek() === "#" || stream.match(/^\/\//, false))) {
        if (stream.match(/^(#|\/\/)\s*@[a-zA-Z0-9_-]+/)) {
          return "meta";
        }
        stream.skipToEnd();
        return "comment";
      }

      // In-place @var = value
      if (!state.seenRequestLine && stream.match(/^@[a-zA-Z0-9_.-]+/)) {
        return "variableName.special";
      }

      // import / run keywords
      if (!state.seenRequestLine && stream.match(/^(import|run)\b/)) {
        return "keyword";
      }

      // Request line method
      if (!state.seenRequestLine && stream.match(HTTP_METHODS)) {
        state.seenRequestLine = true;
        return "keyword";
      }

      // Short GET URL form
      if (!state.seenRequestLine && stream.match(/^https?:\/\/[^\s{]+/)) {
        state.seenRequestLine = true;
        return "url";
      }

      // Header name before ':'
      if (state.seenRequestLine && !state.inBody && stream.match(/^[A-Za-z0-9-]+(?=:)/)) {
        return "propertyName";
      }
    }

    if (state.inScript) {
      if (stream.match(/%\}/)) {
        state.inScript = false;
        return "meta";
      }
      if (stream.match(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/)) return "string";
      if (stream.match(/\b(const|let|var|function|return|if|else|await|async|true|false|null)\b/)) {
        return "keyword";
      }
      if (stream.match(/\b(client|request|response|jsonPath|console|sleep)\b/)) {
        return "propertyName";
      }
      if (stream.match(/\/\/.*$/)) return "comment";
      stream.next();
      return null;
    }

    // HTTP version token on request line
    if (stream.match(/\bHTTP\/(1\.[01]|2(\.0)?( \(Prior Knowledge\))?)/)) {
      return "meta";
    }

    // JSON body strings & numbers
    if (state.inBody) {
      if (stream.match(/"(?:[^"\\]|\\.)*"(?=\s*:)/)) return "propertyName";
      if (stream.match(/"(?:[^"\\]|\\.)*"/)) return "string";
      if (stream.match(/\b(true|false|null)\b/)) return "keyword";
      if (stream.match(/-?\d+(?:\.\d+)?\b/)) return "number";
    }

    stream.next();
    return null;
  },
});

export const jetbrainsHighlightStyle = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.heading, color: "var(--syn-separator)", fontWeight: "700" },
    { tag: tags.keyword, color: "var(--syn-keyword)", fontWeight: "600" },
    { tag: tags.comment, color: "var(--syn-comment)", fontStyle: "italic" },
    { tag: tags.meta, color: "var(--syn-directive)", fontWeight: "600" },
    { tag: tags.special(tags.variableName), color: "var(--syn-variable)", fontWeight: "600" },
    { tag: tags.propertyName, color: "var(--syn-header-name)" },
    { tag: tags.string, color: "var(--syn-string)" },
    { tag: tags.number, color: "var(--syn-number)" },
    { tag: tags.bool, color: "var(--syn-keyword)", fontWeight: "600" },
    { tag: tags.null, color: "var(--syn-keyword)", fontWeight: "600" },
    { tag: tags.url, color: "var(--syn-url)" },
  ])
);
