import { useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cookie,
  Copy,
  Check,
  Lock,
  Trash2,
  XCircle,
  Loader2,
} from "lucide-react";
import type { ExecutionOutcomeDto, SessionInspectorDto } from "../lib/types";
import { ResponseViewer } from "./ResponseViewer";

type ServiceTab = "response" | "headers" | "tests" | "variables" | "cookies" | "curl";

interface ServicesPanelProps {
  runs: ExecutionOutcomeDto[];
  selectedRunId: string | null;
  runningLabel: string | null;
  inspector: SessionInspectorDto | null;
  showSecrets: boolean;
  height: number;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onSelectRun: (runId: string) => void;
  onClearRuns: () => void;
  onClearGlobals: () => void;
  onClearCookies: () => void;
}

export function ServicesPanel({
  runs,
  selectedRunId,
  runningLabel,
  inspector,
  showSecrets,
  height,
  collapsed,
  onToggleCollapse,
  onSelectRun,
  onClearRuns,
  onClearGlobals,
  onClearCookies,
}: ServicesPanelProps) {
  const [activeTab, setActiveTab] = useState<ServiceTab>("response");
  const [copiedCurl, setCopiedCurl] = useState(false);
  const [runFilter, setRunFilter] = useState("");

  const filteredRuns = runFilter.trim()
    ? runs.filter((r) => {
        const q = runFilter.trim().toLowerCase();
        return (
          r.requestName.toLowerCase().includes(q) ||
          r.method.toLowerCase().includes(q) ||
          r.url.toLowerCase().includes(q) ||
          String(r.response?.status ?? "err").includes(q)
        );
      })
    : runs;

  const selectedRun =
    runs.find((r) => r.runId === selectedRunId) ?? filteredRuns[0] ?? runs[0] ?? null;

  const passedTests = selectedRun
    ? selectedRun.tests.filter((t) => t.passed).length
    : 0;
  const totalTests = selectedRun ? selectedRun.tests.length : 0;

  return (
    <section
      className="flex shrink-0 flex-col border-t"
      style={{
        height: collapsed ? 32 : height,
        backgroundColor: "var(--jb-bg-panel)",
        borderColor: "var(--jb-border)",
      }}
    >
      {/* Services Tool Window Header */}
      <div
        className="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs"
        style={{ borderColor: "var(--jb-border-subtle)" }}
      >
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={onToggleCollapse}
            className="flex items-center gap-1.5 font-semibold text-[var(--jb-text)]"
          >
            {collapsed ? (
              <ChevronUp className="h-3.5 w-3.5 text-[var(--jb-text-muted)]" />
            ) : (
              <ChevronDown className="h-3.5 w-3.5 text-[var(--jb-text-muted)]" />
            )}
            Services
          </button>

          {runningLabel && (
            <span className="flex items-center gap-1.5 text-[11px] text-[var(--jb-accent)]">
              <Loader2 className="h-3 w-3 animate-spin" />
              Running {runningLabel}...
            </span>
          )}

          {selectedRun?.response && (
            <div className="flex items-center gap-2 text-[11px]">
              <StatusBadge
                status={selectedRun.response.status}
                text={selectedRun.response.statusText}
              />
              <span className="text-[var(--jb-text-muted)]">
                {selectedRun.response.durationMs} ms
              </span>
              <span className="text-[var(--jb-text-muted)]">
                {formatBytes(selectedRun.response.bodySize)}
              </span>
              {totalTests > 0 && (
                <span
                  className="font-medium"
                  style={{
                    color:
                      passedTests === totalTests
                        ? "var(--jb-run-green)"
                        : "var(--jb-error)",
                  }}
                >
                  Tests {passedTests}/{totalTests}
                </span>
              )}
            </div>
          )}
        </div>

        {/* Service Detail Tabs */}
        {!collapsed && (
          <div className="flex items-center gap-1">
            {(
              [
                ["response", "Response"],
                [
                  "headers",
                  `Headers${selectedRun?.response ? ` (${selectedRun.response.headers.length})` : ""}`,
                ],
                [
                  "tests",
                  `Tests & Logs${
                    selectedRun && (selectedRun.tests.length > 0 || selectedRun.logs.length > 0)
                      ? ` (${selectedRun.tests.length})`
                      : ""
                  }`,
                ],
                [
                  "variables",
                  `Variables${inspector ? ` (${inspector.variables.length})` : ""}`,
                ],
                [
                  "cookies",
                  `Cookies${inspector ? ` (${inspector.cookies.length})` : ""}`,
                ],
                ["curl", "cURL"],
              ] as [ServiceTab, string][]
            ).map(([tab, label]) => (
              <button
                key={tab}
                type="button"
                onClick={() => setActiveTab(tab)}
                className="relative px-2 py-1 text-xs transition-colors"
                style={{
                  color:
                    activeTab === tab ? "var(--jb-text)" : "var(--jb-text-muted)",
                  fontWeight: activeTab === tab ? 600 : 400,
                }}
              >
                {label}
                {activeTab === tab && (
                  <span
                    className="absolute inset-x-1 bottom-0 h-0.5 rounded-full"
                    style={{ backgroundColor: "var(--jb-accent)" }}
                  />
                )}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Body Split: Left Run History Tree + Right Inspector */}
      {!collapsed && (
        <div className="flex min-h-0 flex-1 overflow-hidden">
          {/* Left Run Tree */}
          <div
            className="flex w-64 shrink-0 flex-col border-r"
            style={{ borderColor: "var(--jb-border-subtle)" }}
          >
            <div
              className="flex h-7 shrink-0 items-center justify-between gap-1.5 border-b px-2 text-[11px] text-[var(--jb-text-muted)]"
              style={{ borderColor: "var(--jb-border-subtle)" }}
            >
              <input
                type="text"
                value={runFilter}
                onChange={(e) => setRunFilter(e.target.value)}
                placeholder={`Filter runs (${runs.length})...`}
                className="min-w-0 flex-1 bg-transparent text-[11px] text-[var(--jb-text)] outline-none placeholder:text-[var(--jb-text-dim)]"
              />
              {runs.length > 0 && (
                <button
                  type="button"
                  onClick={onClearRuns}
                  title="Clear run history"
                  className="rounded p-0.5 hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
                >
                  <Trash2 className="h-3 w-3" />
                </button>
              )}
            </div>

            <div className="flex-1 overflow-y-auto py-1 text-xs">
              {filteredRuns.length === 0 ? (
                <div className="px-3 py-3 text-[11px] text-[var(--jb-text-dim)]">
                  {runs.length === 0
                    ? "Click the green ▶ gutter icon next to any request or press Cmd/Ctrl+Enter."
                    : "No runs match filter."}
                </div>
              ) : (
                filteredRuns.map((run) => {
                  const isSelected = selectedRun?.runId === run.runId;
                  return (
                    <button
                      key={run.runId}
                      type="button"
                      onClick={() => onSelectRun(run.runId)}
                      className="flex w-full items-center justify-between gap-1.5 px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--jb-bg-hover)]"
                      style={{
                        backgroundColor: isSelected
                          ? "var(--jb-bg-selected)"
                          : undefined,
                      }}
                    >
                      <div className="flex min-w-0 items-center gap-1.5">
                        {run.isSuccess ? (
                          <CheckCircle2
                            className="h-3.5 w-3.5 shrink-0"
                            style={{ color: "var(--jb-run-green)" }}
                          />
                        ) : (
                          <XCircle
                            className="h-3.5 w-3.5 shrink-0"
                            style={{ color: "var(--jb-error)" }}
                          />
                        )}
                        <span
                          className={`font-mono-code text-[10px] font-bold method-badge-${run.method}`}
                        >
                          {run.method.slice(0, 4)}
                        </span>
                        <span className="truncate">{run.requestName}</span>
                      </div>
                      <span className="shrink-0 font-mono-code text-[10px] text-[var(--jb-text-muted)]">
                        {run.response ? run.response.status : "ERR"}
                      </span>
                    </button>
                  );
                })
              )}
            </div>
          </div>

          {/* Right Detail Area */}
          <div
            className="min-w-0 flex-1 overflow-hidden"
            style={{ backgroundColor: "var(--jb-bg-canvas)" }}
          >
            {activeTab === "response" && (
              <>
                {!selectedRun ? (
                  <EmptyHint text="Run a request to inspect its response here." />
                ) : selectedRun.error ? (
                  <div className="p-4 font-mono-code text-xs select-text">
                    <div
                      className="mb-1 font-semibold"
                      style={{ color: "var(--jb-error)" }}
                    >
                      Request Error ({selectedRun.method} {selectedRun.url})
                    </div>
                    <pre className="whitespace-pre-wrap text-[var(--jb-error)]">
                      {selectedRun.error}
                    </pre>
                  </div>
                ) : selectedRun.response ? (
                  <ResponseViewer
                    response={selectedRun.response}
                    requestLine={`${selectedRun.method} ${selectedRun.url}`}
                    savedOutputPath={selectedRun.savedOutputPath}
                  />
                ) : (
                  <EmptyHint text="No response body returned." />
                )}
              </>
            )}

            {activeTab === "headers" && (
              <div className="h-full overflow-auto p-3 text-xs select-text">
                {!selectedRun ? (
                  <EmptyHint text="No headers to display yet." />
                ) : (
                  <div className="space-y-4">
                    {selectedRun.response && (
                      <div>
                        <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                          Response Headers ({selectedRun.response.headers.length})
                        </div>
                        <table className="w-full border-collapse font-mono-code text-xs">
                          <tbody>
                            {selectedRun.response.headers.map((h, i) => (
                              <tr
                                key={i}
                                className="border-b"
                                style={{ borderColor: "var(--jb-border-subtle)" }}
                              >
                                <td
                                  className="w-56 py-1 pr-3 align-top font-semibold"
                                  style={{ color: "var(--syn-header-name)" }}
                                >
                                  {h.name}
                                </td>
                                <td className="break-all py-1 text-[var(--jb-text)]">
                                  {h.value}
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}

                    <div>
                      <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                        Sent Request Headers ({selectedRun.resolvedHeaders.length})
                      </div>
                      {selectedRun.resolvedHeaders.length === 0 ? (
                        <div className="text-[var(--jb-text-dim)]">No custom headers sent.</div>
                      ) : (
                        <table className="w-full border-collapse font-mono-code text-xs">
                          <tbody>
                            {selectedRun.resolvedHeaders.map((h, i) => (
                              <tr
                                key={i}
                                className="border-b"
                                style={{ borderColor: "var(--jb-border-subtle)" }}
                              >
                                <td
                                  className="w-56 py-1 pr-3 align-top font-semibold"
                                  style={{ color: "var(--syn-header-name)" }}
                                >
                                  {h.name}
                                </td>
                                <td className="break-all py-1 text-[var(--jb-text)]">
                                  {h.value}
                                </td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      )}
                    </div>
                  </div>
                )}
              </div>
            )}

            {activeTab === "tests" && (
              <div className="h-full overflow-auto p-3 text-xs select-text">
                {!selectedRun ? (
                  <EmptyHint text="Run a request with > {% client.test(...) %} scripts to view results." />
                ) : (
                  <div className="space-y-4">
                    <div>
                      <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                        Assertions ({selectedRun.tests.length})
                      </div>
                      {selectedRun.tests.length === 0 ? (
                        <div className="text-[var(--jb-text-dim)]">
                          No client.test() assertions executed.
                        </div>
                      ) : (
                        <div className="space-y-1">
                          {selectedRun.tests.map((t, i) => (
                            <div
                              key={i}
                              className="rounded border px-2.5 py-1.5"
                              style={{ borderColor: "var(--jb-border-subtle)" }}
                            >
                              <div className="flex items-center gap-2">
                                {t.passed ? (
                                  <CheckCircle2
                                    className="h-3.5 w-3.5"
                                    style={{ color: "var(--jb-run-green)" }}
                                  />
                                ) : (
                                  <XCircle
                                    className="h-3.5 w-3.5"
                                    style={{ color: "var(--jb-error)" }}
                                  />
                                )}
                                <span className="font-medium">{t.name}</span>
                              </div>
                              {t.error && (
                                <div
                                  className="mt-1 pl-5 font-mono-code text-[11px]"
                                  style={{ color: "var(--jb-error)" }}
                                >
                                  {t.error}
                                </div>
                              )}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>

                    <div>
                      <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                        Script Console Logs ({selectedRun.logs.length})
                      </div>
                      {selectedRun.logs.length === 0 ? (
                        <div className="text-[var(--jb-text-dim)]">
                          No client.log() output recorded.
                        </div>
                      ) : (
                        <div className="space-y-0.5 font-mono-code text-xs">
                          {selectedRun.logs.map((log, i) => (
                            <div key={i} className="py-0.5">
                              {log}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                )}
              </div>
            )}

            {activeTab === "variables" && (
              <div className="flex h-full flex-col overflow-hidden">
                <div
                  className="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[11px]"
                  style={{ borderColor: "var(--jb-border-subtle)" }}
                >
                  <span className="text-[var(--jb-text-muted)]">
                    {showSecrets
                      ? "Private secrets revealed"
                      : "Private secrets masked (toggle eye icon in top bar)"}
                  </span>
                  {(inspector?.globals.length ?? 0) > 0 && (
                    <button
                      type="button"
                      onClick={onClearGlobals}
                      className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-error)]"
                    >
                      <Trash2 className="h-3 w-3" />
                      Clear client.global
                    </button>
                  )}
                </div>
                <div className="flex-1 overflow-auto p-3 text-xs select-text">
                  {!inspector || inspector.variables.length === 0 ? (
                    <EmptyHint text="No variables loaded. Add http-client.env.json or @var = value declarations." />
                  ) : (
                    <table className="w-full border-collapse font-mono-code text-xs">
                      <tbody>
                        {inspector.variables.map((v) => (
                          <tr
                            key={`${v.source}-${v.name}`}
                            className="border-b"
                            style={{ borderColor: "var(--jb-border-subtle)" }}
                          >
                            <td className="w-32 py-1 pr-2 text-[11px] text-[var(--jb-text-dim)]">
                              <span className="inline-flex items-center gap-1">
                                {v.isSecret && (
                                  <Lock
                                    className="h-3 w-3"
                                    style={{ color: "var(--jb-warn)" }}
                                  />
                                )}
                                {v.source}
                              </span>
                            </td>
                            <td
                              className="w-48 py-1 pr-3 font-semibold"
                              style={{ color: "var(--syn-header-name)" }}
                            >
                              {v.name}
                            </td>
                            <td
                              className="break-all py-1"
                              style={{
                                color:
                                  v.isSecret && !showSecrets
                                    ? "var(--jb-warn)"
                                    : "var(--syn-string)",
                              }}
                            >
                              {v.value}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </div>
            )}

            {activeTab === "cookies" && (
              <div className="flex h-full flex-col overflow-hidden">
                <div
                  className="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[11px]"
                  style={{ borderColor: "var(--jb-border-subtle)" }}
                >
                  <span className="flex items-center gap-1.5 text-[var(--jb-text-muted)]">
                    <Cookie className="h-3 w-3" />
                    .idea/httpRequests/http-client.cookies
                  </span>
                  {(inspector?.cookies.length ?? 0) > 0 && (
                    <button
                      type="button"
                      onClick={onClearCookies}
                      className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-error)]"
                    >
                      <Trash2 className="h-3 w-3" />
                      Clear Cookies
                    </button>
                  )}
                </div>
                <div className="flex-1 overflow-auto p-3 text-xs select-text">
                  {!inspector || inspector.cookies.length === 0 ? (
                    <EmptyHint text="Cookie jar is empty." />
                  ) : (
                    <table className="w-full border-collapse font-mono-code text-xs">
                      <tbody>
                        {inspector.cookies.map((c, i) => (
                          <tr
                            key={i}
                            className="border-b"
                            style={{ borderColor: "var(--jb-border-subtle)" }}
                          >
                            <td className="w-48 py-1 pr-3 text-[var(--jb-text-muted)]">
                              {c.domain}
                              {c.path}
                            </td>
                            <td
                              className="w-40 py-1 pr-3 font-semibold"
                              style={{ color: "var(--syn-header-name)" }}
                            >
                              {c.name}
                            </td>
                            <td className="break-all py-1">{c.value}</td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  )}
                </div>
              </div>
            )}

            {activeTab === "curl" && (
              <div className="flex h-full flex-col overflow-hidden">
                {!selectedRun ? (
                  <EmptyHint text="Run a request to view its cURL command." />
                ) : (
                  <>
                    <div
                      className="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[11px]"
                      style={{ borderColor: "var(--jb-border-subtle)" }}
                    >
                      <span className="text-[var(--jb-text-muted)]">
                        {showSecrets
                          ? "Showing full cURL (secrets included)"
                          : "Private secrets redacted"}
                      </span>
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            await navigator.clipboard.writeText(selectedRun.curl);
                            setCopiedCurl(true);
                            setTimeout(() => setCopiedCurl(false), 1400);
                          } catch {
                            // ignore
                          }
                        }}
                        className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
                      >
                        {copiedCurl ? (
                          <Check className="h-3.5 w-3.5 text-[var(--jb-run-green)]" />
                        ) : (
                          <Copy className="h-3.5 w-3.5" />
                        )}
                        {copiedCurl ? "Copied" : "Copy cURL"}
                      </button>
                    </div>
                    <pre className="flex-1 overflow-auto p-3 font-mono-code text-xs whitespace-pre-wrap select-text">
                      {selectedRun.curl}
                    </pre>
                  </>
                )}
              </div>
            )}
          </div>
        </div>
      )}
    </section>
  );
}

function StatusBadge({ status, text }: { status: number; text: string }) {
  let bg = "rgba(87, 150, 92, 0.2)";
  let color = "var(--jb-run-green)";
  if (status >= 400) {
    bg = "rgba(247, 84, 100, 0.2)";
    color = "var(--jb-error)";
  } else if (status >= 300) {
    bg = "rgba(217, 163, 67, 0.2)";
    color = "var(--jb-warn)";
  } else if (status < 200) {
    bg = "rgba(84, 138, 247, 0.2)";
    color = "var(--jb-info)";
  }
  return (
    <span
      className="rounded px-1.5 py-0.5 font-mono-code text-[11px] font-semibold"
      style={{ backgroundColor: bg, color }}
    >
      {status} {text}
    </span>
  );
}

function EmptyHint({ text }: { text: string }) {
  return (
    <div className="flex h-full items-center justify-center p-4 text-xs text-[var(--jb-text-dim)]">
      {text}
    </div>
  );
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}
