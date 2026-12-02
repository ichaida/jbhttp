import { useState } from "react";
import {
  FileCode2,
  FileJson,
  FilePlus2,
  FolderTree,
  ListTree,
  Lock,
  Play,
  RefreshCw,
} from "lucide-react";
import type { ParsedRequestSummary, WorkspaceFileEntry, WorkspaceInfo } from "../lib/types";

interface ProjectSidebarProps {
  workspace: WorkspaceInfo | null;
  activeTabPath: string | null;
  parsedRequests: ParsedRequestSummary[];
  width: number;
  collapsed: boolean;
  onToggleCollapse: () => void;
  onOpenFile: (entry: WorkspaceFileEntry, isEnvFile: boolean) => void;
  onCreateFile: (name: string) => Promise<void>;
  onRefreshWorkspace: () => void;
  onJumpToRequest: (line: number) => void;
  onRunRequest: (index: number) => void;
}

export function ProjectSidebar({
  workspace,
  activeTabPath,
  parsedRequests,
  width,
  collapsed,
  onToggleCollapse,
  onOpenFile,
  onCreateFile,
  onRefreshWorkspace,
  onJumpToRequest,
  onRunRequest,
}: ProjectSidebarProps) {
  const [sidebarView, setSidebarView] = useState<"project" | "structure">("project");
  const [creating, setCreating] = useState(false);
  const [newFileName, setNewFileName] = useState("");
  const [createErr, setCreateErr] = useState<string | null>(null);

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newFileName.trim()) return;
    try {
      setCreateErr(null);
      await onCreateFile(newFileName.trim());
      setNewFileName("");
      setCreating(false);
    } catch (err) {
      setCreateErr(String(err));
    }
  };

  return (
    <aside className="flex h-full shrink-0">
      {/* JetBrains Left Tool Window Stripe */}
      <div
        className="flex w-9 shrink-0 flex-col items-center gap-1 border-r py-2"
        style={{
          backgroundColor: "var(--jb-bg-panel)",
          borderColor: "var(--jb-border)",
        }}
      >
        <button
          type="button"
          title="Project Files"
          onClick={() => {
            if (!collapsed && sidebarView === "project") {
              onToggleCollapse();
            } else {
              setSidebarView("project");
              if (collapsed) onToggleCollapse();
            }
          }}
          className="flex h-7 w-7 items-center justify-center rounded transition-colors"
          style={{
            backgroundColor:
              !collapsed && sidebarView === "project"
                ? "var(--jb-bg-selected)"
                : "transparent",
            color:
              !collapsed && sidebarView === "project"
                ? "var(--jb-text)"
                : "var(--jb-text-muted)",
          }}
        >
          <FolderTree className="h-4 w-4" />
        </button>

        <button
          type="button"
          title="Requests Structure"
          onClick={() => {
            if (!collapsed && sidebarView === "structure") {
              onToggleCollapse();
            } else {
              setSidebarView("structure");
              if (collapsed) onToggleCollapse();
            }
          }}
          className="flex h-7 w-7 items-center justify-center rounded transition-colors"
          style={{
            backgroundColor:
              !collapsed && sidebarView === "structure"
                ? "var(--jb-bg-selected)"
                : "transparent",
            color:
              !collapsed && sidebarView === "structure"
                ? "var(--jb-text)"
                : "var(--jb-text-muted)",
          }}
        >
          <ListTree className="h-4 w-4" />
        </button>
      </div>

      {/* Tool Window Content */}
      {!collapsed && (
        <div
          className="flex h-full flex-col border-r overflow-hidden"
          style={{
            width,
            backgroundColor: "var(--jb-bg-panel)",
            borderColor: "var(--jb-border)",
          }}
        >
          {/* Tool Window Header */}
          <div
            className="flex h-8 shrink-0 items-center justify-between border-b px-2.5 text-xs font-semibold"
            style={{ borderColor: "var(--jb-border-subtle)" }}
          >
            <span>{sidebarView === "project" ? "Project" : "Structure"}</span>
            {sidebarView === "project" && (
              <div className="flex items-center gap-1">
                <button
                  type="button"
                  title="New .http file"
                  onClick={() => {
                    setCreating((v) => !v);
                    setCreateErr(null);
                  }}
                  className="rounded p-1 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
                >
                  <FilePlus2 className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  title="Reload workspace files"
                  onClick={onRefreshWorkspace}
                  className="rounded p-1 text-[var(--jb-text-muted)] hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </div>

          {sidebarView === "project" ? (
            <div className="flex-1 overflow-y-auto py-1.5 text-xs">
              {creating && (
                <form onSubmit={handleCreateSubmit} className="px-2 pb-2">
                  <input
                    autoFocus
                    type="text"
                    value={newFileName}
                    onChange={(e) => setNewFileName(e.target.value)}
                    placeholder="requests.http"
                    className="w-full rounded border px-2 py-1 text-xs outline-none focus:border-[var(--jb-accent)]"
                    style={{
                      backgroundColor: "var(--jb-bg-input)",
                      borderColor: "var(--jb-border)",
                      color: "var(--jb-text)",
                    }}
                  />
                  {createErr && (
                    <div className="mt-1 text-[11px] text-[var(--jb-error)]">{createErr}</div>
                  )}
                </form>
              )}

              {/* HTTP Request Files */}
              <div className="px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                HTTP Requests ({workspace?.httpFiles.length ?? 0})
              </div>
              {(workspace?.httpFiles ?? []).length === 0 ? (
                <div className="px-3 py-1.5 text-[11px] text-[var(--jb-text-dim)]">
                  No .http files found. Click + to create one.
                </div>
              ) : (
                workspace?.httpFiles.map((f) => {
                  const active = activeTabPath === f.path;
                  return (
                    <button
                      key={f.path}
                      type="button"
                      onClick={() => onOpenFile(f, false)}
                      className="flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors hover:bg-[var(--jb-bg-hover)]"
                      style={{
                        backgroundColor: active ? "var(--jb-bg-selected)" : undefined,
                      }}
                    >
                      <FileCode2
                        className="h-3.5 w-3.5 shrink-0"
                        style={{ color: "var(--jb-run-green)" }}
                      />
                      <span className="truncate">{f.relativePath}</span>
                    </button>
                  );
                })
              )}

              {/* Environment Files */}
              <div className="mt-3 px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                Environments ({workspace?.envFiles.length ?? 0})
              </div>
              {(workspace?.envFiles ?? []).length === 0 ? (
                <div className="px-3 py-1.5 text-[11px] text-[var(--jb-text-dim)]">
                  No http-client.env.json files
                </div>
              ) : (
                workspace?.envFiles.map((f) => {
                  const active = activeTabPath === f.path;
                  return (
                    <button
                      key={f.path}
                      type="button"
                      onClick={() => onOpenFile(f, true)}
                      className="flex w-full items-center gap-2 px-3 py-1.5 text-left transition-colors hover:bg-[var(--jb-bg-hover)]"
                      style={{
                        backgroundColor: active ? "var(--jb-bg-selected)" : undefined,
                      }}
                    >
                      {f.isPrivateEnv ? (
                        <Lock
                          className="h-3.5 w-3.5 shrink-0"
                          style={{ color: "var(--jb-warn)" }}
                        />
                      ) : (
                        <FileJson
                          className="h-3.5 w-3.5 shrink-0"
                          style={{ color: "var(--jb-info)" }}
                        />
                      )}
                      <span className="truncate">{f.relativePath}</span>
                    </button>
                  );
                })
              )}

              {/* Quick Requests Outline under active file */}
              {parsedRequests.length > 0 && (
                <>
                  <div className="mt-3 px-2.5 py-1 text-[11px] font-semibold uppercase tracking-wider text-[var(--jb-text-dim)]">
                    Requests in File ({parsedRequests.length})
                  </div>
                  <RequestList
                    requests={parsedRequests}
                    onJump={onJumpToRequest}
                    onRun={onRunRequest}
                  />
                </>
              )}
            </div>
          ) : (
            <div className="flex-1 overflow-y-auto py-1.5 text-xs">
              {parsedRequests.length === 0 ? (
                <div className="px-3 py-2 text-[11px] text-[var(--jb-text-dim)]">
                  Open an .http file to inspect its requests.
                </div>
              ) : (
                <RequestList
                  requests={parsedRequests}
                  onJump={onJumpToRequest}
                  onRun={onRunRequest}
                />
              )}
            </div>
          )}
        </div>
      )}
    </aside>
  );
}

function RequestList({
  requests,
  onJump,
  onRun,
}: {
  requests: ParsedRequestSummary[];
  onJump: (line: number) => void;
  onRun: (index: number) => void;
}) {
  return (
    <div>
      {requests.map((req) => (
        <div
          key={`${req.index}-${req.line}`}
          onClick={() => onJump(req.line)}
          className="group flex cursor-pointer items-center justify-between gap-1.5 px-3 py-1.5 transition-colors hover:bg-[var(--jb-bg-hover)]"
        >
          <div className="flex min-w-0 items-center gap-1.5">
            <span
              className={`font-mono-code w-10 shrink-0 text-[10px] font-bold method-badge-${req.method}`}
            >
              {shortMethod(req.method)}
            </span>
            <span className="truncate text-[var(--jb-text)]">{req.name}</span>
          </div>
          <button
            type="button"
            title={`Run ${req.name}`}
            onClick={(e) => {
              e.stopPropagation();
              onRun(req.index);
            }}
            className="opacity-0 group-hover:opacity-100 rounded p-0.5 transition-opacity hover:bg-[rgba(87,150,92,0.2)]"
            style={{ color: "var(--jb-run-green)" }}
          >
            <Play className="h-3 w-3 fill-current" />
          </button>
        </div>
      ))}
    </div>
  );
}

function shortMethod(method: string): string {
  switch (method) {
    case "DELETE":
      return "DEL";
    case "OPTIONS":
      return "OPT";
    case "GRAPHQL":
      return "GQL";
    case "WEBSOCKET":
      return "WS";
    default:
      return method.slice(0, 5);
  }
}
