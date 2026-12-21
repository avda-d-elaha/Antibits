export interface AppErrorPayload {
  code: string;
  message: string;
  technicalDetails: string;
  suggestedRecovery: string;
  retryable: boolean;
  diagnosticId: string;
}

export interface AdapterContractSpec {
  id: string;
  displayName: string;
  targetEnvironment: string;
  transport: string;
  phaseTarget: number;
  activeInPhase1: boolean;
}

export interface AppMetadata {
  name: string;
  version: string;
  phase: number;
  phaseLabel: string;
  platform: string;
  arch: string;
  databasePath: string;
  schemaVersion?: number;
  singleInstancePrimary?: boolean;
  dbIntegrityOk?: boolean;
  liveEngineExecution: boolean;
  plannedAdapters: AdapterContractSpec[];
}

export interface GeneralSettings {
  startupBehavior: "welcome" | "restore-last" | "blank";
  maxRecentProjects: number;
  defaultWorkspaceDir: string;
  language: string;
  checkUpdates: boolean;
}

export interface AppearanceSettings {
  theme: "oled-dark";
  accentColor: string;
  fontSize: number;
  editorFont: string;
  editorFontSize: number;
  interfaceScale: 100 | 125 | 150 | 175 | 200;
  reducedMotion: boolean;
}

export interface EngineSettings {
  engineMode: "wsl2-bridge" | "offline-only";
  wslDistro: string;
  reaEnginePath: string;
  reaControllerPath: string;
  autoReconnect: boolean;
  requestTimeoutSecs: number;
}

export interface AiSettings {
  runtimeProvider: "ollama-local";
  localEndpoint: string;
  preferredModel: string;
  includeProjectContext: boolean;
  maxContextTokens: number;
}

export interface ToolsSettings {
  discoveryPaths: string[];
  verifyOnStartup: boolean;
  autoInstallOptional: boolean;
  preferExistingInstallations: boolean;
}

export interface WorkspaceSettings {
  projectsRoot: string;
  artifactsRoot: string;
  tempRoot: string;
  retentionDays: number;
}

export interface PerformanceSettings {
  maxConcurrentJobs: number;
  cpuLimitPercent: number;
  memoryLimitMb: number;
  enableResourceMonitoring: boolean;
}

export interface PrivacySecuritySettings {
  localOnlyOperation: boolean;
  requireExecutionApproval: boolean;
  redactSensitiveLogs: boolean;
  telemetryEnabled: boolean;
}

export interface AppSettings {
  schemaVersion: number;
  general: GeneralSettings;
  appearance: AppearanceSettings;
  engine: EngineSettings;
  ai: AiSettings;
  tools: ToolsSettings;
  workspace: WorkspaceSettings;
  performance: PerformanceSettings;
  privacySecurity: PrivacySecuritySettings;
}

export type ImportInputKind =
  | "executable_pe"
  | "library_dll"
  | "antibits_project"
  | "application_directory"
  | "development_project_file"
  | "other_file";

export interface PathInspectionResult {
  originalPath: string;
  normalizedPath: string;
  fileName: string;
  extension: string | null;
  inputKind: ImportInputKind;
  isDirectory: boolean;
  sizeBytes: number | null;
  readOnly: boolean;
  isEmptyDirectory: boolean | null;
  exceedsRea260Limit: boolean;
  warnings: string[];
  safeNonExecuted: boolean;
  recommendedNextAction: string;
}

export interface SystemMetricsSnapshot {
  osLabel: string;
  cpuUsagePercent: number;
  ramUsedMb: number;
  ramTotalMb: number;
  gpuUsagePercent: number | null;
  gpuStatusNote: string;
  systemDriveFreeGb: number | null;
  systemDriveTotalGb: number | null;
}

export type EngineConnectionState =
  | "offline_phase1"
  | "disconnected"
  | "connected_read_only"
  | "connected_controlled";

export interface EngineStatusSnapshot {
  state: EngineConnectionState;
  engineName: string;
  engineVersion: string | null;
  bridgeProtocolVersion: string;
  liveExecutionEnabled: boolean;
  offlineModeAvailable: boolean;
  summary: string;
}

export type LogLevel = "debug" | "info" | "warn" | "error";

export interface DiagnosticLogEntry {
  id: string;
  timestamp: string;
  level: LogLevel;
  category: string;
  message: string;
  correlationId: string | null;
}

export interface WorkspaceLayoutState {
  activeActivity: string;
  sidebarVisible: boolean;
  assistantVisible: boolean;
  bottomPanelVisible: boolean;
  splitViewEnabled: boolean;
  activeBottomTab: string;
  openTabIds: string[];
  activeTabId: string;
  secondaryTabId: string | null;
}
