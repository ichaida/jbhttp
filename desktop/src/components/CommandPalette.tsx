import { useEffect, useMemo, useState } from "react";
import {
  FileCode2,
  FileJson,
  Layers,
  Play,
  Search,
  Sparkles,
} from "lucide-react";
import type {
  ParsedRequestSummary,
  WorkspaceFileEntry,
  WorkspaceInfo,
} from "../lib/types";

export interface PaletteAction {
  id: string;
  category: "Request" | "File" | "Environment" | "Action";
  label: string;
  sublabel?: string;
  badge?: string;
  onExecute: () => void;
}

interface CommandPaletteProps {
  workspace: WorkspaceInfo | null;
  requests: ParsedRequestSummary[];
  onClose: () => void;
  onJumpToRequest: (line: number) => void;
  onRunRequest: (index: number) => void;
  onOpenFile: (entry: WorkspaceFileEntry, isEnvFile: boolean) => void;
  onSelectEnv: (envName: string | null) => void;
  extraActions: PaletteAction[];
}

export function CommandPalette({
  workspace,
  requests,
  onClose,
  onJumpToRequest,
  onRunRequest,
  onOpenFile,
  onSelectEnv,
  extraActions,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);

  const items = useMemo<PaletteAction[]>(() => {
    const list: PaletteAction[] = [];

    for (const req of requests) {
      list.push({
        id: `run-${req.index}`,
        category: "Request",
        label: req.name,
        sublabel: `${req.url} (line ${req.line})`,
        badge: req.method,
        onExecute: () => {
          onJumpToRequest(req.line);
          onClose();
        },
      });
      list.push({
        id: `exec-${req.index}`,
        category: "Request",
        label: `Run: ${req.name}`,
        sublabel: req.url,
        badge: `▶ ${req.method}`,
        onExecute: () => {
          onRunRequest(req.index);
          onClose();
        },
      });
    }

    for (const f of workspace?.httpFiles ?? []) {
      list.push({
        id: `file-${f.path}`,
        category: "File",
        label: f.relativePath,
        sublabel: "HTTP Request file",
        onExecute: () => {
          onOpenFile(f, false);
          onClose();
        },
      });
    }

    for (const f of workspace?.envFiles ?? []) {
      list.push({
        id: `envfile-${f.path}`,
        category: "File",
        label: f.relativePath,
        sublabel: f.isPrivateEnv ? "Private environment JSON" : "Environment JSON",
        onExecute: () => {
          onOpenFile(f, true);
          onClose();
        },
      });
    }

    for (const env of workspace?.envNames ?? []) {
      list.push({
        id: `env-${env}`,
        category: "Environment",
        label: `Switch Environment → ${env}`,
        sublabel: workspace?.activeEnv === env ? "Currently active" : undefined,
        onExecute: () => {
          onSelectEnv(env);
          onClose();
        },
      });
    }

    list.push(...extraActions);
    return list;
  }, [
    requests,
    workspace,
    extraActions,
    onJumpToRequest,
    onRunRequest,
    onOpenFile,
    onSelectEnv,
    onClose,
  ]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items.slice(0, 24);
    return items
      .filter(
        (it) =>
          it.label.toLowerCase().includes(q) ||
          (it.sublabel ?? "").toLowerCase().includes(q) ||
          (it.badge ?? "").toLowerCase().includes(q) ||
          it.category.toLowerCase().includes(q)
      )
      .slice(0, 24);
  }, [items, query]);

  useEffect(() => {
    setSelectedIdx(0);
  }, [query]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onClose();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      setSelectedIdx((i) => (filtered.length ? (i + 1) % filtered.length : 0));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      setSelectedIdx((i) =>
        filtered.length ? (i - 1 + filtered.length) % filtered.length : 0
      );
    } else if (e.key === "Enter" && filtered[selectedIdx]) {
      e.preventDefault();
      filtered[selectedIdx].onExecute();
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/50 pt-16 p-4"
      onClick={onClose}
    >
      <div
        className="flex w-full max-w-xl flex-col overflow-hidden rounded-lg border shadow-2xl"
        style={{
          backgroundColor: "var(--jb-bg-panel)",
          borderColor: "var(--jb-border)",
        }}
        onClick={(e) => e.stopPropagation()}
        onKeyDown={handleKeyDown}
      >
        <div
          className="flex items-center gap-2 border-b px-3 py-2.5"
          style={{ borderColor: "var(--jb-border)" }}
        >
          <Search className="h-4 w-4 shrink-0 text-[var(--jb-text-muted)]" />
          <input
            autoFocus
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search requests, files, environments, or actions..."
            className="flex-1 bg-transparent text-xs text-[var(--jb-text)] outline-none placeholder:text-[var(--jb-text-dim)]"
          />
          <kbd
            className="rounded px-1.5 py-0.5 font-mono-code text-[10px] text-[var(--jb-text-muted)]"
            style={{ backgroundColor: "var(--jb-bg-elevated)" }}
          >
            ESC
          </kbd>
        </div>

        <div className="max-h-80 overflow-y-auto py-1">
          {filtered.length === 0 ? (
            <div className="px-4 py-6 text-center text-xs text-[var(--jb-text-dim)]">
              No matching requests, files, or actions.
            </div>
          ) : (
            filtered.map((item, idx) => {
              const active = idx === selectedIdx;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setSelectedIdx(idx)}
                  onClick={item.onExecute}
                  className="flex w-full items-center justify-between gap-3 px-3 py-2 text-left text-xs transition-colors"
                  style={{
                    backgroundColor: active ? "var(--jb-bg-selected)" : "transparent",
                  }}
                >
                  <div className="flex min-w-0 items-center gap-2">
                    <CategoryIcon category={item.category} isEnvJson={item.label.endsWith(".json")} />
                    <div className="min-w-0">
                      <div className="truncate font-medium text-[var(--jb-text)]">
                        {item.label}
                      </div>
                      {item.sublabel && (
                        <div className="truncate text-[11px] text-[var(--jb-text-muted)]">
                          {item.sublabel}
                        </div>
                      )}
                    </div>
                  </div>
                  <span className="shrink-0 font-mono-code text-[10px] text-[var(--jb-text-muted)]">
                    {item.badge ?? item.category}
                  </span>
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}

function CategoryIcon({
  category,
  isEnvJson,
}: {
  category: PaletteAction["category"];
  isEnvJson: boolean;
}) {
  switch (category) {
    case "Request":
      return <Play className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--jb-run-green)" }} />;
    case "File":
      return isEnvJson ? (
        <FileJson className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--jb-info)" }} />
      ) : (
        <FileCode2 className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--jb-run-green)" }} />
      );
    case "Environment":
      return <Layers className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--jb-warn)" }} />;
    case "Action":
      return <Sparkles className="h-3.5 w-3.5 shrink-0" style={{ color: "var(--jb-accent)" }} />;
  }
}
