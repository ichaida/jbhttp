import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Eye,
  EyeOff,
  FolderOpen,
  Moon,
  Play,
  Search,
  Sun,
  Terminal,
  ShieldCheck,
  Loader2,
} from "lucide-react";
import type { WorkspaceInfo } from "../lib/types";

interface TopToolbarProps {
  workspace: WorkspaceInfo | null;
  theme: "dark" | "light";
  showSecrets: boolean;
  isRunningAll: boolean;
  canRunActive: boolean;
  onPickWorkspace: () => void;
  onSelectEnv: (envName: string | null) => void;
  onRunAll: () => void;
  onOpenCurlImport: () => void;
  onOpenCommandPalette: () => void;
  onToggleSecrets: () => void;
  onToggleTheme: () => void;
}

export function TopToolbar({
  workspace,
  theme,
  showSecrets,
  isRunningAll,
  canRunActive,
  onPickWorkspace,
  onSelectEnv,
  onRunAll,
  onOpenCurlImport,
  onOpenCommandPalette,
  onToggleSecrets,
  onToggleTheme,
}: TopToolbarProps) {
  const folderName = workspace?.root
    ? workspace.root.split(/[\\/]/).filter(Boolean).pop() ?? workspace.root
    : "No Workspace";

  const handleDragMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    // Only drag on primary button press on non-interactive titlebar background
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button, select, input, a, [data-no-drag='true']")) {
      return;
    }
    if (e.detail === 2) {
      void getCurrentWindow().toggleMaximize().catch(() => {});
    } else {
      void getCurrentWindow().startDragging().catch(() => {});
    }
  };

  return (
    <header
      data-tauri-drag-region
      onMouseDown={handleDragMouseDown}
      className="jb-drag-region flex h-10 shrink-0 items-center justify-between border-b px-3 pl-[78px]"
      style={{
        backgroundColor: "var(--jb-bg-panel)",
        borderColor: "var(--jb-border)",
      }}
    >
      {/* Left: JetBrains-style project switcher pill */}
      <div className="flex items-center gap-2">
        <button
          type="button"
          onClick={onPickWorkspace}
          title={workspace?.root ?? "Open Workspace Folder"}
          className="jb-no-drag flex items-center gap-2 rounded-md px-2 py-1 text-xs font-medium transition-colors hover:bg-[var(--jb-bg-hover)]"
        >
          <span
            className="flex h-5 w-5 items-center justify-center rounded text-[10px] font-bold text-white"
            style={{ backgroundColor: "var(--jb-accent)" }}
          >
            JB
          </span>
          <span className="max-w-[180px] truncate text-[var(--jb-text)]">
            {folderName}
          </span>
          <FolderOpen className="h-3.5 w-3.5 text-[var(--jb-text-muted)]" />
        </button>

        {workspace?.hasPrivateEnv && (
          <span
            title="http-client.private.env.json loaded"
            className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px]"
            style={{
              backgroundColor: "var(--jb-bg-elevated)",
              color: "var(--jb-run-green)",
            }}
          >
            <ShieldCheck className="h-3 w-3" />
            private env
          </span>
        )}
      </div>

      {/* Center: Draggable titlebar area + IntelliJ Search Everywhere pill */}
      <div
        data-tauri-drag-region
        className="flex flex-1 items-center justify-center px-4"
      >
        <button
          type="button"
          onClick={onOpenCommandPalette}
          title="Go to Request, File, or Action (Cmd/Ctrl+K)"
          className="jb-no-drag flex w-full max-w-[280px] items-center justify-between gap-2 rounded-md border px-2.5 py-1 text-[11px] text-[var(--jb-text-muted)] transition-colors hover:border-[var(--jb-accent)] hover:text-[var(--jb-text)]"
          style={{
            backgroundColor: "var(--jb-bg-canvas)",
            borderColor: "var(--jb-border)",
          }}
        >
          <span className="flex items-center gap-1.5 truncate">
            <Search className="h-3 w-3 shrink-0" />
            Search requests, files, envs...
          </span>
          <kbd
            className="rounded px-1 py-0.2 font-mono-code text-[10px]"
            style={{ backgroundColor: "var(--jb-bg-elevated)" }}
          >
            ⌘K
          </kbd>
        </button>
      </div>

      {/* Right: Run widget (JetBrains New UI Run Configuration bar) + Tools */}
      <div className="jb-no-drag flex items-center gap-2">
        {/* Environment Selector */}
        <div
          data-no-drag="true"
          className="flex items-center gap-1.5 rounded-md border px-2 py-1 text-xs"
          style={{
            backgroundColor: "var(--jb-bg-canvas)",
            borderColor: "var(--jb-border)",
          }}
        >
          <span className="text-[var(--jb-text-muted)]">Env:</span>
          <select
            value={workspace?.activeEnv ?? ""}
            onChange={(e) => onSelectEnv(e.target.value || null)}
            className="bg-transparent text-xs font-medium text-[var(--jb-text)] outline-none cursor-pointer"
          >
            <option value="">No environment</option>
            {(workspace?.envNames ?? []).map((env) => (
              <option key={env} value={env}>
                {env}
              </option>
            ))}
          </select>
        </div>

        {/* Run All Button */}
        <button
          type="button"
          disabled={!canRunActive || isRunningAll}
          onClick={onRunAll}
          title="Run all requests in active .http file (Cmd/Ctrl+Shift+Enter)"
          className="flex items-center gap-1.5 rounded-md px-2.5 py-1 text-xs font-medium transition-colors disabled:opacity-40"
          style={{
            backgroundColor: "rgba(87, 150, 92, 0.16)",
            color: "var(--jb-run-green)",
          }}
        >
          {isRunningAll ? (
            <Loader2 className="h-3.5 w-3.5 animate-spin" />
          ) : (
            <Play className="h-3.5 w-3.5 fill-current" />
          )}
          Run All
        </button>

        <div className="h-4 w-px bg-[var(--jb-border)]" />

        {/* cURL Import */}
        <button
          type="button"
          onClick={onOpenCurlImport}
          title="Convert cURL to .http request"
          className="flex items-center gap-1 rounded-md px-2 py-1 text-xs text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
        >
          <Terminal className="h-3.5 w-3.5" />
          cURL
        </button>

        {/* Secret Visibility Toggle */}
        <button
          type="button"
          onClick={onToggleSecrets}
          title={
            showSecrets
              ? "Private secrets revealed — click to mask"
              : "Private secrets masked — click to reveal"
          }
          className="flex items-center gap-1 rounded-md px-2 py-1 text-xs transition-colors hover:bg-[var(--jb-bg-hover)]"
          style={{
            color: showSecrets ? "var(--jb-warn)" : "var(--jb-text-muted)",
          }}
        >
          {showSecrets ? (
            <Eye className="h-3.5 w-3.5" />
          ) : (
            <EyeOff className="h-3.5 w-3.5" />
          )}
        </button>

        {/* Dark / Light Theme Toggle */}
        <button
          type="button"
          onClick={onToggleTheme}
          title={`Switch to ${theme === "dark" ? "Light" : "Dark"} JetBrains theme`}
          className="rounded-md p-1 text-[var(--jb-text-muted)] transition-colors hover:bg-[var(--jb-bg-hover)] hover:text-[var(--jb-text)]"
        >
          {theme === "dark" ? (
            <Sun className="h-3.5 w-3.5" />
          ) : (
            <Moon className="h-3.5 w-3.5" />
          )}
        </button>
      </div>
    </header>
  );
}
