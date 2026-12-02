import { useState } from "react";
import { Check, Copy, Terminal, X } from "lucide-react";
import { convertCurl } from "../lib/tauri";

interface CurlModalProps {
  mode: "import" | "export";
  exportedCurl?: string;
  secretsRedacted?: boolean;
  onClose: () => void;
  onInsertHttp?: (httpSnippet: string) => void;
}

export function CurlModal({
  mode,
  exportedCurl,
  secretsRedacted,
  onClose,
  onInsertHttp,
}: CurlModalProps) {
  const [curlInput, setCurlInput] = useState("");
  const [convertedHttp, setConvertedHttp] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const handleConvert = async () => {
    try {
      setError(null);
      const res = await convertCurl(curlInput);
      setConvertedHttp(res);
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
      onClick={onClose}
    >
      <div
        className="flex w-full max-w-2xl flex-col overflow-hidden rounded-lg border shadow-2xl"
        style={{
          backgroundColor: "var(--jb-bg-panel)",
          borderColor: "var(--jb-border)",
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center justify-between border-b px-4 py-2.5"
          style={{ borderColor: "var(--jb-border)" }}
        >
          <div className="flex items-center gap-2 text-xs font-semibold">
            <Terminal className="h-4 w-4 text-[var(--jb-accent)]" />
            {mode === "import" ? "Convert cURL to .http Request" : "Export Request as cURL"}
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-3 p-4 text-xs">
          {mode === "import" ? (
            <>
              <div>
                <label className="mb-1 block text-[var(--jb-text-muted)]">
                  Paste cURL command
                </label>
                <textarea
                  rows={5}
                  value={curlInput}
                  onChange={(e) => setCurlInput(e.target.value)}
                  placeholder={`curl -X POST https://api.example.com/items -H "Content-Type: application/json" -d '{"name":"demo"}'`}
                  className="w-full rounded border p-2.5 font-mono-code text-xs outline-none focus:border-[var(--jb-accent)] select-text"
                  style={{
                    backgroundColor: "var(--jb-bg-input)",
                    borderColor: "var(--jb-border)",
                    color: "var(--jb-text)",
                  }}
                />
              </div>

              {error && <div className="text-[var(--jb-error)]">{error}</div>}

              {convertedHttp && (
                <div>
                  <label className="mb-1 block text-[var(--jb-text-muted)]">
                    Generated JetBrains .http request
                  </label>
                  <pre
                    className="max-h-48 overflow-auto rounded border p-2.5 font-mono-code text-xs select-text"
                    style={{
                      backgroundColor: "var(--jb-bg-canvas)",
                      borderColor: "var(--jb-border)",
                    }}
                  >
                    {convertedHttp}
                  </pre>
                </div>
              )}

              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={handleConvert}
                  disabled={!curlInput.trim()}
                  className="rounded px-3 py-1.5 font-medium text-white disabled:opacity-40"
                  style={{ backgroundColor: "var(--jb-accent)" }}
                >
                  Convert
                </button>
                {convertedHttp && onInsertHttp && (
                  <button
                    type="button"
                    onClick={() => {
                      onInsertHttp(`\n### Imported from cURL\n${convertedHttp}`);
                      onClose();
                    }}
                    className="rounded px-3 py-1.5 font-medium text-white"
                    style={{ backgroundColor: "var(--jb-run-green)" }}
                  >
                    Insert into Editor
                  </button>
                )}
              </div>
            </>
          ) : (
            <>
              {secretsRedacted && (
                <div
                  className="rounded border px-3 py-1.5 text-[11px]"
                  style={{
                    borderColor: "var(--jb-warn)",
                    color: "var(--jb-warn)",
                  }}
                >
                  Private environment secrets are redacted. Toggle the eye icon in the toolbar to include them.
                </div>
              )}
              <pre
                className="max-h-80 overflow-auto rounded border p-3 font-mono-code text-xs whitespace-pre-wrap select-text"
                style={{
                  backgroundColor: "var(--jb-bg-canvas)",
                  borderColor: "var(--jb-border)",
                }}
              >
                {exportedCurl ?? ""}
              </pre>
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={async () => {
                    if (!exportedCurl) return;
                    try {
                      await navigator.clipboard.writeText(exportedCurl);
                      setCopied(true);
                      setTimeout(() => setCopied(false), 1400);
                    } catch {
                      // ignore
                    }
                  }}
                  className="flex items-center gap-1.5 rounded px-3 py-1.5 font-medium text-white"
                  style={{ backgroundColor: "var(--jb-accent)" }}
                >
                  {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
                  {copied ? "Copied!" : "Copy to Clipboard"}
                </button>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
