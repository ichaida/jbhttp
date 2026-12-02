import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  ExecutionOutcomeDto,
  ParsedFileDto,
  ResolvedPreviewDto,
  RunProgressEvent,
  SessionInspectorDto,
  WorkspaceFileEntry,
  WorkspaceInfo,
} from "./types";

export async function openWorkspace(path?: string | null): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("open_workspace", { path: path ?? null });
}

export async function pickWorkspaceFolder(): Promise<string | null> {
  const selected = await openDialog({
    directory: true,
    multiple: false,
    title: "Open Workspace Folder",
  });
  return typeof selected === "string" ? selected : null;
}

export async function readFile(path: string): Promise<string> {
  return invoke<string>("read_file", { path });
}

export async function writeFile(path: string, content: string): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("write_file", { path, content });
}

export async function createHttpFile(relativeName: string): Promise<WorkspaceFileEntry> {
  return invoke<WorkspaceFileEntry>("create_http_file", { relativeName });
}

export async function parseHttpContent(
  content: string,
  path?: string | null
): Promise<ParsedFileDto> {
  return invoke<ParsedFileDto>("parse_http_content", { content, path: path ?? null });
}

export async function setEnvironment(envName: string | null): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("set_environment", { envName });
}

export async function getSessionInspector(params: {
  filePath?: string | null;
  content?: string | null;
  requestIndex?: number | null;
  showSecrets: boolean;
}): Promise<SessionInspectorDto> {
  return invoke<SessionInspectorDto>("get_session_inspector", {
    filePath: params.filePath ?? null,
    content: params.content ?? null,
    requestIndex: params.requestIndex ?? null,
    showSecrets: params.showSecrets,
  });
}

export async function previewResolved(params: {
  filePath: string;
  content: string;
  requestIndex: number;
  showSecrets: boolean;
}): Promise<ResolvedPreviewDto> {
  return invoke<ResolvedPreviewDto>("preview_resolved", params);
}

export async function runRequest(params: {
  filePath: string;
  content: string;
  requestIndex: number;
  showSecrets: boolean;
}): Promise<ExecutionOutcomeDto> {
  return invoke<ExecutionOutcomeDto>("run_request", params);
}

export async function runAllRequests(params: {
  filePath: string;
  content: string;
  showSecrets: boolean;
}): Promise<ExecutionOutcomeDto[]> {
  return invoke<ExecutionOutcomeDto[]>("run_all_requests", params);
}

export async function convertCurl(curlCmd: string): Promise<string> {
  return invoke<string>("convert_curl", { curlCmd });
}

export async function clearGlobals(): Promise<void> {
  return invoke<void>("clear_globals");
}

export async function clearCookies(): Promise<void> {
  return invoke<void>("clear_cookies");
}

export async function onRunProgress(
  handler: (ev: RunProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<RunProgressEvent>("jbhttp://run-progress", (event) => {
    handler(event.payload);
  });
}
