import { useState } from "react";
import {
  ChevronsDownUp,
  ChevronsUpDown,
  Code2,
  Play,
  Plus,
  Save,
  Terminal,
} from "lucide-react";

interface EditorToolbarProps {
  isDirty: boolean;
  isJsonFile: boolean;
  showResolvedPreview: boolean;
  requestCount: number;
  onSave: () => void;
  onRunAll: () => void;
  onInsertTemplate: (snippet: string) => void;
  onToggleResolvedPreview: () => void;
  onExportCurl: () => void;
  onFoldAll: () => void;
  onUnfoldAll: () => void;
}

const TEMPLATES: { label: string; snippet: string }[] = [
  {
    label: "GET Request",
    snippet: `\n### GET Request\n# @name get-example\nGET {{baseUrl}}/endpoint\nAccept: application/json\n`,
  },
  {
    label: "POST JSON + Test",
    snippet: `\n### POST JSON\n# @name create-item\nPOST {{baseUrl}}/items\nContent-Type: application/json\n\n{\n  "name": "sample",\n  "id": "{{$uuid}}"\n}\n\n> {%\nclient.test("Created", () => {\n    client.assert(response.status === 201 || response.status === 200);\n});\n%}\n`,
  },
  {
    label: "GraphQL Query",
    snippet: `\n### GraphQL Query\n# @name graphql-query\nGRAPHQL {{baseUrl}}/graphql\n\nquery GetItems($limit: Int!) {\n  items(limit: $limit) {\n    id\n    name\n  }\n}\n\n{\n  "limit": 10\n}\n`,
  },
  {
    label: "WebSocket Session",
    snippet: `\n### WebSocket Echo\n# @name ws-echo\nWEBSOCKET ws://localhost:8080/ws\n\n{"type": "ping"}\n===\n=== wait-for-server\n`,
  },
  {
    label: "Multipart Upload",
    snippet: `\n### Multipart Upload\n# @name upload\nPOST {{baseUrl}}/upload\nContent-Type: multipart/form-data; boundary=WebAppBoundary\n\n--WebAppBoundary\nContent-Disposition: form-data; name="field"\n\nhello\n--WebAppBoundary\nContent-Disposition: form-data; name="file"; filename="sample.txt"\nContent-Type: text/plain\n\n< ./sample.txt\n--WebAppBoundary--\n`,
  },
];

export function EditorToolbar({
  isDirty,
  isJsonFile,
  showResolvedPreview,
  requestCount,
  onSave,
  onRunAll,
  onInsertTemplate,
  onToggleResolvedPreview,
  onExportCurl,
  onFoldAll,
  onUnfoldAll,
}: EditorToolbarProps) {
  const [menuOpen, setMenuOpen] = useState(false);

  return (
    <div
      className="relative flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs"
      style={{
        backgroundColor: "var(--jb-bg-panel)",
        borderColor: "var(--jb-border-subtle)",
      }}
    >
      <div className="flex items-center gap-1.5">
        {!isJsonFile && (
          <>
            <button
              type="button"
              onClick={onRunAll}
              disabled={requestCount === 0}
              className="flex items-center gap-1 rounded px-2 py-0.5 font-medium transition-colors hover:bg-[var(--jb-bg-hover)] disabled:opacity-40"
              style={{ color: "var(--jb-run-green)" }}
            >
              <Play className="h-3 w-3 fill-current" />
              Run All ({requestCount})
            </button>

            <div className="relative">
              <button
                type="button"
                onClick={() => setMenuOpen((v) => !v)}
                className="flex items-center gap-1 rounded px-2 py-0.5 text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
              >
                <Plus className="h-3.5 w-3.5" />
                Add Request
              </button>
              {menuOpen && (
                <div
                  className="absolute left-0 top-7 z-30 w-48 rounded-md border py-1 shadow-xl"
                  style={{
                    backgroundColor: "var(--jb-bg-elevated)",
                    borderColor: "var(--jb-border)",
                  }}
                >
                  {TEMPLATES.map((t) => (
                    <button
                      key={t.label}
                      type="button"
                      onClick={() => {
                        onInsertTemplate(t.snippet);
                        setMenuOpen(false);
                      }}
                      className="flex w-full items-center px-3 py-1.5 text-left text-xs text-[var(--jb-text)] hover:bg-[var(--jb-bg-selected)]"
                    >
                      {t.label}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <button
              type="button"
              onClick={onToggleResolvedPreview}
              className="flex items-center gap-1 rounded px-2 py-0.5 transition-colors hover:bg-[var(--jb-bg-hover)]"
              style={{
                backgroundColor: showResolvedPreview ? "var(--jb-bg-selected)" : undefined,
                color: showResolvedPreview ? "var(--jb-text)" : "var(--jb-text-muted)",
              }}
            >
              <Code2 className="h-3.5 w-3.5" />
              Resolved Preview
            </button>

            <button
              type="button"
              onClick={onExportCurl}
              disabled={requestCount === 0}
              className="flex items-center gap-1 rounded px-2 py-0.5 text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)] disabled:opacity-40"
            >
              <Terminal className="h-3.5 w-3.5" />
              Export cURL
            </button>

            <div className="mx-1 h-3.5 w-px bg-[var(--jb-border)]" />
          </>
        )}

        {/* Fold All / Unfold All (works for both .http and .env.json!) */}
        <button
          type="button"
          onClick={onFoldAll}
          title="Collapse All blocks"
          className="rounded p-1 text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
        >
          <ChevronsDownUp className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={onUnfoldAll}
          title="Expand All blocks"
          className="rounded p-1 text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
        >
          <ChevronsUpDown className="h-3.5 w-3.5" />
        </button>

        {isJsonFile && (
          <span className="ml-2 text-[11px] text-[var(--jb-text-muted)]">
            Environment JSON — saving reloads environments automatically
          </span>
        )}
      </div>

      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onSave}
          disabled={!isDirty}
          title="Save file (Cmd/Ctrl+S)"
          className="flex items-center gap-1 rounded px-2 py-0.5 text-xs transition-colors hover:bg-[var(--jb-bg-hover)] disabled:opacity-40"
          style={{
            color: isDirty ? "var(--jb-accent)" : "var(--jb-text-muted)",
          }}
        >
          <Save className="h-3.5 w-3.5" />
          {isDirty ? "Save*" : "Saved"}
        </button>
      </div>
    </div>
  );
}
