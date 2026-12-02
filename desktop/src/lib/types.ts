export type Protocol = "Http" | "GraphQl" | "WebSocket";

export interface WorkspaceFileEntry {
  path: string;
  relativePath: string;
  name: string;
  isPrivateEnv: boolean;
}

export interface WorkspaceInfo {
  root: string;
  httpFiles: WorkspaceFileEntry[];
  envFiles: WorkspaceFileEntry[];
  envNames: string[];
  activeEnv: string | null;
  hasPrivateEnv: boolean;
}

export interface RequestDirectivesDto {
  noRedirect: boolean;
  noCookieJar: boolean;
  noLog: boolean;
  timeoutMs: number | null;
}

export interface ParsedRequestSummary {
  index: number;
  name: string;
  line: number;
  protocol: Protocol;
  method: string;
  url: string;
  hasPreScript: boolean;
  hasResponseHandler: boolean;
  directives: RequestDirectivesDto;
}

export interface ParsedFileDto {
  requests: ParsedRequestSummary[];
  variableCount: number;
  imports: string[];
  parseError: string | null;
}

export interface Header {
  name: string;
  value: string;
}

export interface WsTranscriptEntry {
  direction: "Sent" | "Received";
  message: string;
}

export interface HttpResponseDto {
  status: number;
  statusText: string;
  version: string;
  headers: Header[];
  body: string;
  bodySize: number;
  contentType: string | null;
  charset: string | null;
  durationMs: number;
  wsMessages: WsTranscriptEntry[];
}

export interface TestResult {
  name: string;
  passed: boolean;
  error: string | null;
}

export interface ExecutionOutcomeDto {
  runId: string;
  timestamp: string;
  filePath: string;
  requestName: string;
  requestIndex: number;
  protocol: Protocol;
  method: string;
  url: string;
  resolvedHeaders: Header[];
  resolvedBody: string;
  curl: string;
  response: HttpResponseDto | null;
  tests: TestResult[];
  logs: string[];
  savedOutputPath: string | null;
  error: string | null;
  isSuccess: boolean;
}

export interface RunProgressEvent {
  filePath: string;
  requestIndex: number;
  requestName: string;
  stage: "started" | "finished";
  outcome: ExecutionOutcomeDto | null;
}

export interface VariableRowDto {
  name: string;
  value: string;
  source: string;
  isSecret: boolean;
}

export interface CookieEntry {
  domain: string;
  path: string;
  name: string;
  value: string;
  expires: number | null;
}

export interface SessionInspectorDto {
  variables: VariableRowDto[];
  globals: [string, string][];
  cookies: CookieEntry[];
  activeEnv: string | null;
}

export interface ResolvedPreviewDto {
  formattedHttp: string;
  curl: string;
  secretsRedacted: boolean;
}

export interface OpenTab {
  path: string;
  relativePath: string;
  name: string;
  content: string;
  savedContent: string;
  isEnvFile: boolean;
  isPrivateEnv: boolean;
}
