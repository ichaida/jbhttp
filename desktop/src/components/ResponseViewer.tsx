import { useMemo, useState } from "react";
import { Check, Code2, Copy, Search, WrapText, X } from "lucide-react";
import type { HttpResponseDto } from "../lib/types";

interface ResponseViewerProps {
  response: HttpResponseDto;
  requestLine?: string;
  savedOutputPath: string | null;
}

export function ResponseViewer({
  response,
  requestLine,
  savedOutputPath,
}: ResponseViewerProps) {
  const [wrap, setWrap] = useState(true);
  const [prettyMode, setPrettyMode] = useState(true);
  const [copied, setCopied] = useState(false);
  const [searchTerm, setSearchTerm] = useState("");

  const { formatted, isJson } = useMemo(() => {
    const looksJson =
      (response.contentType ?? "").toLowerCase().includes("json") ||
      response.body.trimStart().startsWith("{") ||
      response.body.trimStart().startsWith("[");
    if (prettyMode && looksJson && response.body.trim().length > 0) {
      try {
        return {
          formatted: JSON.stringify(JSON.parse(response.body), null, 2),
          isJson: true,
        };
      } catch {
        // Fall back to raw text
      }
    }
    return { formatted: response.body, isJson: false };
  }, [response.body, response.contentType, prettyMode]);

  const matchCount = useMemo(() => {
    const q = searchTerm.trim();
    if (!q) return 0;
    const lowerText = formatted.toLowerCase();
    const lowerQ = q.toLowerCase();
    let count = 0;
    let idx = 0;
    while ((idx = lowerText.indexOf(lowerQ, idx)) !== -1) {
      count++;
      idx += lowerQ.length;
    }
    return count;
  }, [formatted, searchTerm]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(formatted);
      setCopied(true);
      setTimeout(() => setCopied(false), 1400);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  };

  if (response.wsMessages.length > 0) {
    return (
      <div className="h-full overflow-auto p-3 font-mono-code text-xs select-text">
        {response.wsMessages.map((m, i) => (
          <div key={i} className="mb-1.5 flex gap-2">
            <span
              className="shrink-0 font-bold"
              style={{
                color: m.direction === "Sent" ? "var(--jb-warn)" : "var(--jb-run-green)",
              }}
            >
              {m.direction === "Sent" ? "SENT >>>" : "RECV <<<"}
            </span>
            <span className="whitespace-pre-wrap break-all">{m.message}</span>
          </div>
        ))}
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div
        className="flex h-7 shrink-0 items-center justify-between gap-2 border-b px-3 text-[11px]"
        style={{ borderColor: "var(--jb-border-subtle)" }}
      >
        <div className="flex min-w-0 items-center gap-2 text-[var(--jb-text-muted)]">
          {requestLine && (
            <span className="max-w-[320px] truncate font-mono-code text-[11px] text-[var(--jb-text)]">
              {requestLine}
            </span>
          )}
          <span className="shrink-0">{response.contentType ?? "text/plain"}</span>
          {savedOutputPath && (
            <span className="truncate" style={{ color: "var(--jb-warn)" }}>
              Saved → {savedOutputPath}
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          {/* Inline response search */}
          <div
            className="flex items-center gap-1 rounded border px-1.5 py-0.5"
            style={{
              backgroundColor: "var(--jb-bg-input)",
              borderColor: "var(--jb-border)",
            }}
          >
            <Search className="h-3 w-3 text-[var(--jb-text-dim)]" />
            <input
              type="text"
              value={searchTerm}
              onChange={(e) => setSearchTerm(e.target.value)}
              placeholder="Find in response..."
              className="w-28 bg-transparent text-[11px] text-[var(--jb-text)] outline-none placeholder:text-[var(--jb-text-dim)]"
            />
            {searchTerm && (
              <>
                <span className="font-mono-code text-[10px] text-[var(--jb-text-muted)]">
                  {matchCount}
                </span>
                <button
                  type="button"
                  onClick={() => setSearchTerm("")}
                  className="text-[var(--jb-text-muted)] hover:text-[var(--jb-text)]"
                >
                  <X className="h-2.5 w-2.5" />
                </button>
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => setPrettyMode((p) => !p)}
            title="Toggle Pretty / Raw response body"
            className="flex items-center gap-1 rounded px-1.5 py-0.5 transition-colors hover:bg-[var(--jb-bg-hover)]"
            style={{ color: prettyMode ? "var(--jb-accent)" : "var(--jb-text-muted)" }}
          >
            <Code2 className="h-3 w-3" />
            {prettyMode ? "Pretty" : "Raw"}
          </button>

          <button
            type="button"
            onClick={() => setWrap((w) => !w)}
            title="Toggle line wrap"
            className="rounded px-1.5 py-0.5 transition-colors hover:bg-[var(--jb-bg-hover)]"
            style={{ color: wrap ? "var(--jb-accent)" : "var(--jb-text-muted)" }}
          >
            <WrapText className="h-3.5 w-3.5" />
          </button>

          <button
            type="button"
            onClick={handleCopy}
            title="Copy response body"
            className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
          >
            {copied ? (
              <Check className="h-3.5 w-3.5 text-[var(--jb-run-green)]" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
            {copied ? "Copied" : "Copy"}
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-auto p-3 font-mono-code text-xs select-text">
        {formatted.length === 0 ? (
          <span className="italic text-[var(--jb-text-dim)]">&lt;empty response body&gt;</span>
        ) : searchTerm.trim().length > 0 ? (
          <pre className={wrap ? "m-0 whitespace-pre-wrap break-words" : "m-0 whitespace-pre"}>
            <HighlightedSearchText text={formatted} query={searchTerm.trim()} />
          </pre>
        ) : isJson ? (
          <pre className={wrap ? "m-0 whitespace-pre-wrap break-words" : "m-0 whitespace-pre"}>
            {formatted.split("\n").map((line, i) => (
              <JsonLine key={i} line={line} />
            ))}
          </pre>
        ) : (
          <pre className={wrap ? "m-0 whitespace-pre-wrap break-words" : "m-0 whitespace-pre"}>
            {formatted}
          </pre>
        )}
      </div>
    </div>
  );
}

function HighlightedSearchText({ text, query }: { text: string; query: string }) {
  const escaped = query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const parts = text.split(new RegExp(`(${escaped})`, "gi"));
  return (
    <>
      {parts.map((part, idx) =>
        part.toLowerCase() === query.toLowerCase() ? (
          <mark
            key={idx}
            className="rounded px-0.5 text-[var(--jb-text)]"
            style={{ backgroundColor: "rgba(217, 163, 67, 0.38)" }}
          >
            {part}
          </mark>
        ) : (
          <span key={idx}>{part}</span>
        )
      )}
    </>
  );
}

function JsonLine({ line }: { line: string }) {
  const keyMatch = /^(\s*)("(?:[^"\\]|\\.)*")(: )(.*)$/.exec(line);
  if (keyMatch) {
    const [, indent, key, colon, rest] = keyMatch;
    return (
      <div>
        <span>{indent}</span>
        <span style={{ color: "var(--syn-header-name)" }}>{key}</span>
        <span style={{ color: "var(--jb-text-dim)" }}>{colon}</span>
        <JsonValue raw={rest} />
      </div>
    );
  }
  const indentMatch = /^(\s*)(.*)$/.exec(line);
  return (
    <div>
      <span>{indentMatch?.[1] ?? ""}</span>
      <JsonValue raw={indentMatch?.[2] ?? line} />
    </div>
  );
}

function JsonValue({ raw }: { raw: string }) {
  const hasComma = raw.endsWith(",");
  const core = hasComma ? raw.slice(0, -1) : raw;

  let color = "var(--jb-text)";
  if (core.startsWith('"') && core.endsWith('"')) {
    color = "var(--syn-string)";
  } else if (core === "true" || core === "false" || core === "null") {
    color = "var(--syn-keyword)";
  } else if (/^-?\d+(\.\d+)?([eE][+-]?\d+)?$/.test(core)) {
    color = "var(--syn-number)";
  } else if (
    core === "{" ||
    core === "}" ||
    core === "[" ||
    core === "]" ||
    core === "{}" ||
    core === "[]"
  ) {
    color = "var(--jb-text-dim)";
  }

  return (
    <>
      <span style={{ color }}>{core}</span>
      {hasComma && <span style={{ color: "var(--jb-text-dim)" }}>,</span>}
    </>
  );
}
