interface StatusBarProps {
  workspaceRoot: string | null;
  activeEnv: string | null;
  globalsCount: number;
  cursor: { line: number; col: number };
  fileType: string;
  statusNote: string;
}

export function StatusBar({
  workspaceRoot,
  activeEnv,
  globalsCount,
  cursor,
  fileType,
  statusNote,
}: StatusBarProps) {
  return (
    <footer
      className="flex h-6 shrink-0 items-center justify-between border-t px-3 text-[11px] text-[var(--jb-text-muted)]"
      style={{
        backgroundColor: "var(--jb-bg-panel)",
        borderColor: "var(--jb-border)",
      }}
    >
      <div className="flex min-w-0 items-center gap-3">
        <span className="truncate">{statusNote || workspaceRoot || "Ready"}</span>
      </div>

      <div className="flex shrink-0 items-center gap-3">
        <span>
          Env: <strong className="text-[var(--jb-text)]">{activeEnv ?? "none"}</strong>
        </span>
        <span>
          Globals: <strong className="text-[var(--jb-text)]">{globalsCount}</strong>
        </span>
        <span>
          Ln {cursor.line}, Col {cursor.col}
        </span>
        <span>UTF-8</span>
        <span>{fileType}</span>
      </div>
    </footer>
  );
}
