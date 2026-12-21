export type CapabilityExecutionMode = "read_only" | "gated_phase5" | "unavailable";

export interface ReaControllerStatus {
  service: string;
  mode: string;
  executionAllowed: boolean;
  approvalIssuanceEnabled: boolean;
  binaryExecutionEnabled: boolean;
  deploymentStage: string;
}

export interface ReaAdapterHealth {
  id: string;
  tool: string;
  available: boolean;
  version: string | null;
  path: string | null;
  capabilities: string[];
  note: string | null;
}

export interface ReaToolchainsSnapshot {
  wsl: Record<string, boolean>;
  pythonModules: Record<string, boolean>;
  windowsHost: Record<string, boolean>;
}

export interface EngineHealthReport {
  status: import("./ipc").EngineStatusSnapshot;
  checkedAt: string;
  latencyMs: number;
  correlationId: string;
  wslDistro: string;
  offlineForcedBySetting: boolean;
  resolvedControllerPath: string;
  resolvedEnginePath: string | null;
  resolvedAutopilotRoot: string | null;
  controller: ReaControllerStatus | null;
  adapters: ReaAdapterHealth[];
  toolchains: ReaToolchainsSnapshot | null;
  privilegeBoundaryNotes: string[];
  diagnostics: string[];
}

export interface EngineCapabilityDescriptor {
  id: string;
  name: string;
  category: string;
  description: string;
  reaSubcommand: string;
  executionMode: CapabilityExecutionMode;
  supportedInPhase4: boolean;
  availableNow: boolean;
  unavailableReason: string | null;
  requiresTarget: boolean;
  supportedInputKinds: string[];
  requiredTools: string[];
  availableTools: string[];
  missingTools: string[];
  expectedOutputs: string[];
  requiredPermissions: string[];
  isolationRequirements: string[];
  dependencies: string[];
}

export interface CachedEngineStateBundle {
  health: EngineHealthReport | null;
  capabilities: EngineCapabilityDescriptor[];
  capturedAt: string | null;
}

export type OperationSelectionMode = "recommended" | "custom" | "preset";

export interface OperationPreset {
  id: string;
  name: string;
  description: string;
  operationIds: string[];
  builtIn: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface PlannedOperationStep {
  operationId: string;
  name: string;
  category: string;
  reaSubcommand: string;
  executionMode: CapabilityExecutionMode;
  requiresTarget: boolean;
  expectedOutputs: string[];
  requiredTools: string[];
  dependencies: string[];
}

export interface RejectedOperationItem {
  operationId: string;
  name: string;
  reason: string;
}

export interface OperationPlanRequest {
  mode: OperationSelectionMode;
  customOperationIds: string[];
  presetId: string | null;
  projectId: string | null;
  projectName: string | null;
  targetPath: string | null;
  targetInputKind: string | null;
}

export interface OperationPlan {
  planId: string;
  generatedAt: string;
  mode: OperationSelectionMode;
  presetName: string | null;
  projectId: string | null;
  projectName: string | null;
  targetPath: string | null;
  targetWslPath: string | null;
  targetInputKind: string | null;
  selectedOperations: PlannedOperationStep[];
  rejectedOperations: RejectedOperationItem[];
  requiredTools: string[];
  availableTools: string[];
  missingDependencies: string[];
  expectedOutputs: string[];
  requiredPermissions: string[];
  isolationRequirements: string[];
  executionDependencies: string[];
  estimatedResourceUsage: string;
  canExecuteNow: boolean;
  blockingReasons: string[];
  warnings: string[];
}

export interface ExecuteReadOnlyRequest {
  operationIds: string[];
  mode: OperationSelectionMode;
  presetName: string | null;
  projectId: string | null;
  projectName: string | null;
  targetPath: string | null;
  targetInputKind: string | null;
  attachToProjectManifest: boolean;
  manifestPath: string | null;
}

export type EngineStepStatus =
  | "pending"
  | "running"
  | "completed"
  | "failed"
  | "cancelled"
  | "skipped";

export interface EngineStepResult {
  stepIndex: number;
  operationId: string;
  operationName: string;
  reaSubcommand: string;
  status: EngineStepStatus;
  startedAt: string;
  finishedAt: string;
  durationMs: number;
  exitCode: number | null;
  summary: string;
  outputJson: unknown;
  rawStdout: string | null;
  stderrExcerpt: string | null;
  errorMessage: string | null;
}

export interface EngineRunRecord {
  runId: string;
  correlationId: string;
  dedupKey: string;
  projectId: string | null;
  projectName: string | null;
  targetPath: string | null;
  mode: OperationSelectionMode;
  presetName: string | null;
  status: EngineStepStatus;
  startedAt: string;
  finishedAt: string | null;
  durationMs: number;
  steps: EngineStepResult[];
  summary: string;
  errorMessage: string | null;
  savedReportPath: string | null;
}

export interface EngineRunEvent {
  seq: number;
  eventId: string;
  runId: string;
  correlationId: string;
  operationId: string | null;
  operationName: string | null;
  status: EngineStepStatus;
  message: string;
  timestamp: string;
}

export type ReaArtifactSource = "windows_sandbox" | "wsl_rea" | "antibits_run";

export interface ReaArtifactSummary {
  id: string;
  title: string;
  category: string;
  source: ReaArtifactSource;
  format: string;
  displayPath: string;
  relativeGroup: string;
  sizeBytes: number;
  modifiedAt: string | null;
  readableOffline: boolean;
}

export interface ReaArtifactListResponse {
  artifacts: ReaArtifactSummary[];
  wslOnline: boolean;
  scannedRoots: string[];
  notes: string[];
}

export interface ReaArtifactContent {
  id: string;
  title: string;
  source: ReaArtifactSource;
  format: string;
  displayPath: string;
  sizeBytes: number;
  modifiedAt: string | null;
  content: string;
  truncated: boolean;
  readOnly: boolean;
  untrustedDataNotice: string;
  highlights: [string, string][];
}
