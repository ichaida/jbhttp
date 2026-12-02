import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { FileCode2, FileJson, Lock, X } from "lucide-react";
import type {
  ExecutionOutcomeDto,
  OpenTab,
  ParsedFileDto,
  ResolvedPreviewDto,
  SessionInspectorDto,
  WorkspaceFileEntry,
  WorkspaceInfo,
} from "./lib/types";
import {
  clearCookies,
  clearGlobals,
  createHttpFile,
  getSessionInspector,
  onRunProgress,
  openWorkspace,
  parseHttpContent,
  pickWorkspaceFolder,
  previewResolved,
  readFile,
  runAllRequests,
  runRequest,
  setEnvironment,
  writeFile,
} from "./lib/tauri";
import { TopToolbar } from "./components/TopToolbar";
import { ProjectSidebar } from "./components/ProjectSidebar";
import { EditorToolbar } from "./components/EditorToolbar";
import { HttpEditor } from "./editor/HttpEditor";
import { ServicesPanel } from "./components/ServicesPanel";
import { StatusBar } from "./components/StatusBar";
import { CurlModal } from "./components/CurlModal";
import { CommandPalette, type PaletteAction } from "./components/CommandPalette";
import { BrandIcon } from "./components/BrandIcon";

export default function App() {
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [workspace, setWorkspace] = useState<WorkspaceInfo | null>(null);
  const [tabs, setTabs] = useState<OpenTab[]>([]);
  const [activeTabPath, setActiveTabPath] = useState<string | null>(null);
  const [parsed, setParsed] = useState<ParsedFileDto>({
    requests: [],
    variableCount: 0,
    imports: [],
    parseError: null,
  });

  const [sidebarWidth, setSidebarWidth] = useState(248);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [servicesHeight, setServicesHeight] = useState(300);
  const [servicesCollapsed, setServicesCollapsed] = useState(false);

  const [showSecrets, setShowSecrets] = useState(false);
  const [showResolvedPreview, setShowResolvedPreview] = useState(false);
  const [resolvedPreview, setResolvedPreview] = useState<ResolvedPreviewDto | null>(null);

  const [runs, setRuns] = useState<ExecutionOutcomeDto[]>([]);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [runningRequestIndex, setRunningRequestIndex] = useState<number | null>(null);
  const [runningLabel, setRunningLabel] = useState<string | null>(null);
  const [isRunningAll, setIsRunningAll] = useState(false);

  const [inspector, setInspector] = useState<SessionInspectorDto | null>(null);
  const [cursor, setCursor] = useState({ line: 1, col: 1 });
  const [jumpToLine, setJumpToLine] = useState<{ line: number; nonce: number } | null>(null);
  const [foldCommand, setFoldCommand] = useState<{
    action: "foldAll" | "unfoldAll";
    nonce: number;
  } | null>(null);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [statusNote, setStatusNote] = useState("Ready");

  const [curlModal, setCurlModal] = useState<
    | { mode: "import" }
    | { mode: "export"; curl: string; secretsRedacted: boolean }
    | null
  >(null);

  const activeTab = useMemo(
    () => tabs.find((t) => t.path === activeTabPath) ?? null,
    [tabs, activeTabPath]
  );

  // Determine which request is closest to cursor (for Resolved Preview & Export cURL)
  const focusedRequestIndex = useMemo(() => {
    if (parsed.requests.length === 0) return null;
    let chosen = parsed.requests[0].index;
    for (const r of parsed.requests) {
      if (r.line <= cursor.line) {
        chosen = r.index;
      }
    }
    return chosen;
  }, [parsed.requests, cursor.line]);

  // Apply theme attribute to root html element
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
  }, [theme]);

  const openFileTab = useCallback(
    async (entry: WorkspaceFileEntry, isEnvFile: boolean) => {
      const existing = tabs.find((t) => t.path === entry.path);
      if (existing) {
        setActiveTabPath(existing.path);
        return;
      }
      try {
        const content = await readFile(entry.path);
        const tab: OpenTab = {
          path: entry.path,
          relativePath: entry.relativePath,
          name: entry.name,
          content,
          savedContent: content,
          isEnvFile,
          isPrivateEnv: entry.isPrivateEnv,
        };
        setTabs((prev) => [...prev, tab]);
        setActiveTabPath(tab.path);
        setStatusNote(`Opened ${entry.relativePath}`);
      } catch (err) {
        setStatusNote(`Failed to open file: ${String(err)}`);
      }
    },
    [tabs]
  );

  const loadWorkspace = useCallback(async (dirPath?: string | null) => {
    try {
      const info = await openWorkspace(dirPath ?? null);
      setWorkspace(info);
      setTabs([]);
      setActiveTabPath(null);
      setStatusNote(`Workspace: ${info.root}`);

      if (info.httpFiles.length > 0) {
        const first = info.httpFiles[0];
        const content = await readFile(first.path);
        const tab: OpenTab = {
          path: first.path,
          relativePath: first.relativePath,
          name: first.name,
          content,
          savedContent: content,
          isEnvFile: false,
          isPrivateEnv: false,
        };
        setTabs([tab]);
        setActiveTabPath(tab.path);
      }
    } catch (err) {
      setStatusNote(`Workspace error: ${String(err)}`);
    }
  }, []);

  // Load initial workspace on startup
  useEffect(() => {
    void loadWorkspace(null);
  }, [loadWorkspace]);

  // Subscribe to Tauri v2 run-all progress events
  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void onRunProgress((ev) => {
      if (ev.stage === "started") {
        setRunningRequestIndex(ev.requestIndex);
        setRunningLabel(ev.requestName);
      } else if (ev.stage === "finished" && ev.outcome) {
        const outcome = ev.outcome;
        setRuns((prev) => [outcome, ...prev].slice(0, 100));
        setSelectedRunId(outcome.runId);
      }
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      unlisten?.();
    };
  }, []);

  // Live debounced parsing of active .http file
  useEffect(() => {
    if (!activeTab || activeTab.isEnvFile) {
      setParsed({ requests: [], variableCount: 0, imports: [], parseError: null });
      return;
    }
    const timer = setTimeout(() => {
      void parseHttpContent(activeTab.content, activeTab.path).then(setParsed);
    }, 120);
    return () => clearTimeout(timer);
  }, [activeTab?.path, activeTab?.content, activeTab?.isEnvFile]);

  // Refresh session inspector (variables, globals, cookies)
  const refreshInspector = useCallback(async () => {
    try {
      const snap = await getSessionInspector({
        filePath: activeTab?.path ?? null,
        content: activeTab && !activeTab.isEnvFile ? activeTab.content : null,
        requestIndex: focusedRequestIndex,
        showSecrets,
      });
      setInspector(snap);
    } catch {
      // ignore
    }
  }, [activeTab, focusedRequestIndex, showSecrets]);

  useEffect(() => {
    void refreshInspector();
  }, [refreshInspector, workspace?.activeEnv, runs.length]);

  // Refresh Resolved Preview when enabled
  useEffect(() => {
    if (
      !showResolvedPreview ||
      !activeTab ||
      activeTab.isEnvFile ||
      focusedRequestIndex === null
    ) {
      setResolvedPreview(null);
      return;
    }
    let cancelled = false;
    void previewResolved({
      filePath: activeTab.path,
      content: activeTab.content,
      requestIndex: focusedRequestIndex,
      showSecrets,
    })
      .then((res) => {
        if (!cancelled) setResolvedPreview(res);
      })
      .catch(() => {
        if (!cancelled) setResolvedPreview(null);
      });
    return () => {
      cancelled = true;
    };
  }, [
    showResolvedPreview,
    activeTab,
    focusedRequestIndex,
    showSecrets,
    workspace?.activeEnv,
    runs.length,
  ]);

  const handleSaveActive = useCallback(async () => {
    if (!activeTab) return;
    try {
      const updatedWs = await writeFile(activeTab.path, activeTab.content);
      setWorkspace(updatedWs);
      setTabs((prev) =>
        prev.map((t) =>
          t.path === activeTab.path ? { ...t, savedContent: t.content } : t
        )
      );
      setStatusNote(`Saved ${activeTab.relativePath}`);
      void refreshInspector();
    } catch (err) {
      setStatusNote(`Save failed: ${String(err)}`);
    }
  }, [activeTab, refreshInspector]);

  const handleRunSingle = useCallback(
    async (requestIndex: number) => {
      if (!activeTab || activeTab.isEnvFile) return;
      const reqName =
        parsed.requests.find((r) => r.index === requestIndex)?.name ?? `#${requestIndex}`;
      setRunningRequestIndex(requestIndex);
      setRunningLabel(reqName);
      setServicesCollapsed(false);
      setStatusNote(`Running ${reqName}...`);

      try {
        const outcome = await runRequest({
          filePath: activeTab.path,
          content: activeTab.content,
          requestIndex,
          showSecrets,
        });
        setRuns((prev) => [outcome, ...prev].slice(0, 100));
        setSelectedRunId(outcome.runId);
        setStatusNote(
          outcome.error
            ? `${reqName} failed: ${outcome.error}`
            : `${reqName} → ${outcome.response?.status ?? ""} (${outcome.response?.durationMs ?? 0} ms)`
        );
      } catch (err) {
        setStatusNote(`Run error: ${String(err)}`);
      } finally {
        setRunningRequestIndex(null);
        setRunningLabel(null);
        void refreshInspector();
      }
    },
    [activeTab, parsed.requests, showSecrets, refreshInspector]
  );

  const handleRunAll = useCallback(async () => {
    if (!activeTab || activeTab.isEnvFile || parsed.requests.length === 0) return;
    setIsRunningAll(true);
    setServicesCollapsed(false);
    setStatusNote(`Running all ${parsed.requests.length} requests...`);
    try {
      const outcomes = await runAllRequests({
        filePath: activeTab.path,
        content: activeTab.content,
        showSecrets,
      });
      const failed = outcomes.filter((o) => !o.isSuccess).length;
      setStatusNote(`Completed ${outcomes.length} requests (${failed} failed)`);
    } catch (err) {
      setStatusNote(`Run All error: ${String(err)}`);
    } finally {
      setIsRunningAll(false);
      setRunningRequestIndex(null);
      setRunningLabel(null);
      void refreshInspector();
    }
  }, [activeTab, parsed.requests.length, showSecrets, refreshInspector]);

  const handleInsertSnippet = useCallback(
    (snippet: string) => {
      if (!activeTab || activeTab.isEnvFile) return;
      setTabs((prev) =>
        prev.map((t) =>
          t.path === activeTab.path
            ? { ...t, content: `${t.content.trimEnd()}\n${snippet}` }
            : t
        )
      );
    },
    [activeTab]
  );

  const handleExportCurl = useCallback(async () => {
    if (!activeTab || activeTab.isEnvFile || focusedRequestIndex === null) return;
    try {
      const res = await previewResolved({
        filePath: activeTab.path,
        content: activeTab.content,
        requestIndex: focusedRequestIndex,
        showSecrets,
      });
      setCurlModal({
        mode: "export",
        curl: res.curl,
        secretsRedacted: res.secretsRedacted,
      });
    } catch (err) {
      setStatusNote(`Export cURL failed: ${String(err)}`);
    }
  }, [activeTab, focusedRequestIndex, showSecrets]);

  // Drag resizers for Sidebar width and Services height
  const dragRef = useRef<"sidebar" | "services" | null>(null);
  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      if (dragRef.current === "sidebar") {
        setSidebarWidth(Math.max(180, Math.min(480, e.clientX - 36)));
      } else if (dragRef.current === "services") {
        const nextH = window.innerHeight - e.clientY - 24;
        setServicesHeight(Math.max(140, Math.min(window.innerHeight - 200, nextH)));
      }
    };
    const onUp = () => {
      dragRef.current = null;
      document.body.style.cursor = "";
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, []);

  // Global IDE keyboard shortcuts (Cmd/Ctrl + K / B / J)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;
      const lower = e.key.toLowerCase();
      if (lower === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      } else if (lower === "b") {
        e.preventDefault();
        setSidebarCollapsed((c) => !c);
      } else if (lower === "j") {
        e.preventDefault();
        setServicesCollapsed((c) => !c);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const paletteActions = useMemo<PaletteAction[]>(
    () => [
      {
        id: "act-run-all",
        category: "Action",
        label: "Run All Requests in Active File",
        badge: "⌘⇧↵",
        onExecute: () => {
          setPaletteOpen(false);
          void handleRunAll();
        },
      },
      {
        id: "act-fold-all",
        category: "Action",
        label: "Editor: Collapse All Folded Blocks",
        onExecute: () => {
          setPaletteOpen(false);
          setFoldCommand({ action: "foldAll", nonce: Date.now() });
        },
      },
      {
        id: "act-unfold-all",
        category: "Action",
        label: "Editor: Expand All Folded Blocks",
        onExecute: () => {
          setPaletteOpen(false);
          setFoldCommand({ action: "unfoldAll", nonce: Date.now() });
        },
      },
      {
        id: "act-resolved",
        category: "Action",
        label: "Toggle Resolved Request Preview",
        onExecute: () => {
          setPaletteOpen(false);
          setShowResolvedPreview((v) => !v);
        },
      },
      {
        id: "act-curl-import",
        category: "Action",
        label: "Convert cURL to .http Request",
        onExecute: () => {
          setPaletteOpen(false);
          setCurlModal({ mode: "import" });
        },
      },
      {
        id: "act-secrets",
        category: "Action",
        label: showSecrets ? "Mask Private Env Secrets" : "Reveal Private Env Secrets",
        onExecute: () => {
          setPaletteOpen(false);
          setShowSecrets((v) => !v);
        },
      },
      {
        id: "act-theme",
        category: "Action",
        label: `Switch to ${theme === "dark" ? "Light" : "Dark"} JetBrains Theme`,
        onExecute: () => {
          setPaletteOpen(false);
          setTheme((t) => (t === "dark" ? "light" : "dark"));
        },
      },
    ],
    [handleRunAll, showSecrets, theme]
  );

  const closeTab = (path: string) => {
    setTabs((prev) => {
      const next = prev.filter((t) => t.path !== path);
      if (activeTabPath === path) {
        setActiveTabPath(next[next.length - 1]?.path ?? null);
      }
      return next;
    });
  };

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden">
      {/* Top IDE Toolbar */}
      <TopToolbar
        workspace={workspace}
        theme={theme}
        showSecrets={showSecrets}
        isRunningAll={isRunningAll}
        canRunActive={Boolean(activeTab && !activeTab.isEnvFile && parsed.requests.length > 0)}
        onPickWorkspace={async () => {
          const picked = await pickWorkspaceFolder();
          if (picked) await loadWorkspace(picked);
        }}
        onSelectEnv={async (envName) => {
          const updated = await setEnvironment(envName);
          setWorkspace(updated);
          setStatusNote(`Environment: ${envName ?? "none"}`);
        }}
        onRunAll={handleRunAll}
        onOpenCurlImport={() => setCurlModal({ mode: "import" })}
        onOpenCommandPalette={() => setPaletteOpen(true)}
        onToggleSecrets={() => setShowSecrets((v) => !v)}
        onToggleTheme={() => setTheme((t) => (t === "dark" ? "light" : "dark"))}
      />

      {/* Main Middle Area: Sidebar + Editor + Services */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        <ProjectSidebar
          workspace={workspace}
          activeTabPath={activeTabPath}
          parsedRequests={parsed.requests}
          width={sidebarWidth}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed((c) => !c)}
          onOpenFile={openFileTab}
          onCreateFile={async (name) => {
            const entry = await createHttpFile(name);
            const updatedWs = await openWorkspace(null);
            setWorkspace(updatedWs);
            await openFileTab(entry, false);
          }}
          onRefreshWorkspace={async () => {
            const updated = await openWorkspace(null);
            setWorkspace(updated);
            setStatusNote("Reloaded workspace");
          }}
          onJumpToRequest={(line) =>
            setJumpToLine({ line, nonce: Date.now() })
          }
          onRunRequest={handleRunSingle}
        />

        {/* Sidebar resize handle */}
        {!sidebarCollapsed && (
          <div
            onMouseDown={() => {
              dragRef.current = "sidebar";
              document.body.style.cursor = "col-resize";
            }}
            className="w-1 shrink-0 cursor-col-resize bg-transparent transition-colors hover:bg-[var(--jb-accent)]"
          />
        )}

        {/* Right Column: Editor Tabs + CodeMirror + Bottom Services Tool Window */}
        <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
          {/* Open Editor Tabs */}
          <div
            className="flex h-8 shrink-0 items-center overflow-x-auto border-b"
            style={{
              backgroundColor: "var(--jb-bg-panel)",
              borderColor: "var(--jb-border)",
            }}
          >
            {tabs.map((tab) => {
              const isActive = tab.path === activeTabPath;
              const dirty = tab.content !== tab.savedContent;
              return (
                <div
                  key={tab.path}
                  onClick={() => setActiveTabPath(tab.path)}
                  className="group relative flex h-full cursor-pointer items-center gap-1.5 border-r px-3 text-xs"
                  style={{
                    backgroundColor: isActive
                      ? "var(--jb-tab-active-bg)"
                      : "transparent",
                    borderColor: "var(--jb-border-subtle)",
                    color: isActive ? "var(--jb-text)" : "var(--jb-text-muted)",
                  }}
                >
                  {isActive && (
                    <span
                      className="absolute inset-x-0 bottom-0 h-0.5"
                      style={{ backgroundColor: "var(--jb-accent)" }}
                    />
                  )}
                  {tab.isPrivateEnv ? (
                    <Lock className="h-3.5 w-3.5" style={{ color: "var(--jb-warn)" }} />
                  ) : tab.isEnvFile ? (
                    <FileJson className="h-3.5 w-3.5" style={{ color: "var(--jb-info)" }} />
                  ) : (
                    <FileCode2
                      className="h-3.5 w-3.5"
                      style={{ color: "var(--jb-run-green)" }}
                    />
                  )}
                  <span className="max-w-[180px] truncate">{tab.name}</span>
                  {dirty && (
                    <span
                      className="h-1.5 w-1.5 rounded-full"
                      style={{ backgroundColor: "var(--jb-accent)" }}
                    />
                  )}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      closeTab(tab.path);
                    }}
                    className="ml-1 rounded p-0.5 opacity-60 hover:bg-[var(--jb-bg-hover)] hover:opacity-100"
                  >
                    <X className="h-3 w-3" />
                  </button>
                </div>
              );
            })}
          </div>

          {/* Active Editor Area */}
          {activeTab ? (
            <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
              <EditorToolbar
                isDirty={activeTab.content !== activeTab.savedContent}
                isJsonFile={activeTab.isEnvFile}
                showResolvedPreview={showResolvedPreview}
                requestCount={parsed.requests.length}
                onSave={handleSaveActive}
                onRunAll={handleRunAll}
                onInsertTemplate={handleInsertSnippet}
                onToggleResolvedPreview={() => setShowResolvedPreview((v) => !v)}
                onExportCurl={handleExportCurl}
                onFoldAll={() => setFoldCommand({ action: "foldAll", nonce: Date.now() })}
                onUnfoldAll={() => setFoldCommand({ action: "unfoldAll", nonce: Date.now() })}
              />

              {parsed.parseError && !activeTab.isEnvFile && (
                <div
                  className="shrink-0 border-b px-3 py-1 text-xs"
                  style={{
                    backgroundColor: "rgba(247, 84, 100, 0.14)",
                    borderColor: "var(--jb-error)",
                    color: "var(--jb-error)",
                  }}
                >
                  {parsed.parseError}
                </div>
              )}

              <div className="flex min-h-0 flex-1 overflow-hidden">
                <div className="min-w-0 flex-1 overflow-hidden">
                  <HttpEditor
                    fileKey={activeTab.path}
                    value={activeTab.content}
                    isJson={activeTab.isEnvFile}
                    requests={parsed.requests}
                    variables={inspector?.variables ?? []}
                    runningRequestIndex={runningRequestIndex}
                    jumpToLine={jumpToLine}
                    foldCommand={foldCommand}
                    onChange={(next) => {
                      setTabs((prev) =>
                        prev.map((t) =>
                          t.path === activeTab.path ? { ...t, content: next } : t
                        )
                      );
                    }}
                    onSave={handleSaveActive}
                    onRunRequest={handleRunSingle}
                    onRunAll={handleRunAll}
                    onCursorChange={(line, col) => setCursor({ line, col })}
                  />
                </div>

                {/* Optional Split Resolved Preview Drawer */}
                {showResolvedPreview && !activeTab.isEnvFile && (
                  <div
                    className="flex w-[38%] shrink-0 flex-col border-l overflow-hidden"
                    style={{
                      backgroundColor: "var(--jb-bg-panel)",
                      borderColor: "var(--jb-border)",
                    }}
                  >
                    <div
                      className="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[11px] text-[var(--jb-text-muted)]"
                      style={{ borderColor: "var(--jb-border-subtle)" }}
                    >
                      <span>Resolved Request Preview</span>
                      {resolvedPreview?.secretsRedacted && (
                        <span style={{ color: "var(--jb-warn)" }}>secrets redacted</span>
                      )}
                    </div>
                    <pre className="flex-1 overflow-auto p-3 font-mono-code text-xs whitespace-pre-wrap select-text">
                      {resolvedPreview?.formattedHttp ??
                        "Place cursor on a request to preview interpolated variables."}
                    </pre>
                  </div>
                )}
              </div>
            </div>
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center gap-3 text-xs text-[var(--jb-text-dim)]">
              <BrandIcon size={56} />
              <div className="text-sm font-semibold text-[var(--jb-text)]">
                jbhttp — JetBrains HTTP Client
              </div>
              <div>
                Select a .http file in the Project sidebar, press <kbd className="rounded bg-[var(--jb-bg-elevated)] px-1.5 py-0.5 font-mono-code text-[11px] text-[var(--jb-text)]">⌘K</kbd>, or open a workspace folder.
              </div>
            </div>
          )}

          {/* Services horizontal resize handle */}
          {!servicesCollapsed && (
            <div
              onMouseDown={() => {
                dragRef.current = "services";
                document.body.style.cursor = "row-resize";
              }}
              className="h-1 shrink-0 cursor-row-resize bg-transparent transition-colors hover:bg-[var(--jb-accent)]"
            />
          )}

          {/* Bottom JetBrains Services Tool Window */}
          <ServicesPanel
            runs={runs}
            selectedRunId={selectedRunId}
            runningLabel={runningLabel}
            inspector={inspector}
            showSecrets={showSecrets}
            height={servicesHeight}
            collapsed={servicesCollapsed}
            onToggleCollapse={() => setServicesCollapsed((c) => !c)}
            onSelectRun={setSelectedRunId}
            onClearRuns={() => {
              setRuns([]);
              setSelectedRunId(null);
            }}
            onClearGlobals={async () => {
              await clearGlobals();
              void refreshInspector();
              setStatusNote("Cleared client.global variables");
            }}
            onClearCookies={async () => {
              await clearCookies();
              void refreshInspector();
              setStatusNote("Cleared cookie jar");
            }}
          />
        </main>
      </div>

      {/* Bottom IDE Status Bar */}
      <StatusBar
        workspaceRoot={workspace?.root ?? null}
        activeEnv={workspace?.activeEnv ?? null}
        globalsCount={inspector?.globals.length ?? 0}
        cursor={cursor}
        fileType={activeTab?.isEnvFile ? "JSON (Environment)" : "HTTP Request"}
        statusNote={statusNote}
      />

      {/* cURL Import / Export Modal */}
      {curlModal && (
        <CurlModal
          mode={curlModal.mode}
          exportedCurl={curlModal.mode === "export" ? curlModal.curl : undefined}
          secretsRedacted={
            curlModal.mode === "export" ? curlModal.secretsRedacted : undefined
          }
          onClose={() => setCurlModal(null)}
          onInsertHttp={handleInsertSnippet}
        />
      )}

      {/* Search Everywhere / Command Palette (Cmd/Ctrl+K) */}
      {paletteOpen && (
        <CommandPalette
          workspace={workspace}
          requests={parsed.requests}
          onClose={() => setPaletteOpen(false)}
          onJumpToRequest={(line) => setJumpToLine({ line, nonce: Date.now() })}
          onRunRequest={handleRunSingle}
          onOpenFile={openFileTab}
          onSelectEnv={async (envName) => {
            const updated = await setEnvironment(envName);
            setWorkspace(updated);
            setStatusNote(`Environment: ${envName ?? "none"}`);
          }}
          extraActions={paletteActions}
        />
      )}
    </div>
  );
}
