import type { OperationSelectionMode } from "./engine";

export type JobStageState =
  | "pending"
  | "waiting_for_approval"
  | "queued"
  | "running"
  | "paused"
  | "completed"
  | "failed"
  | "cancelled"
  | "skipped"
  | "interrupted"
  | "unavailable";

export interface JobControlsAvailability {
  canStart: boolean;
  canApprove: boolean;
  canPause: boolean;
  pauseUnavailableReason: string | null;
  canResumeCheckpoint: boolean;
  resumeCheckpointId: string | null;
  canStop: boolean;
  canRetry: boolean;
  canOpenResults: boolean;
}

export interface PipelineStageRecord {
  id: string;
  jobId: string;
  stageIndex: number;
  operationId: string;
  stageName: string;
  category: string;
  toolInUse: string;
  reaSubcommand: string;
  status: JobStageState;
  startedAt: string | null;
  finishedAt: string | null;
  durationMs: number;
  exitCode: number | null;
  progressMeasurable: boolean;
  progressPercent: number | null;
  message: string;
  failureReason: string | null;
  recoveryActions: string[];
  generatedArtifacts: string[];
  outputJson: unknown;
  rawStdout: string | null;
  stderrExcerpt: string | null;
}

export interface JobCheckpointRecord {
  checkpointId: string;
  jobId: string;
  label: string;
  stageIndex: number;
  completedOperationIds: string[];
  remainingOperationIds: string[];
  targetPath: string | null;
  targetSha256: string | null;
  resumable: boolean;
  notes: string;
  createdAt: string;
}

export interface PipelineJobRecord {
  jobId: string;
  correlationId: string;
  dedupKey: string;
  title: string;
  projectId: string | null;
  projectName: string | null;
  manifestPath: string | null;
  targetPath: string | null;
  targetInputKind: string | null;
  mode: OperationSelectionMode;
  presetName: string | null;
  status: JobStageState;
  requiresApproval: boolean;
  approvedAt: string | null;
  startedAt: string | null;
  finishedAt: string | null;
  durationMs: number;
  completedStages: number;
  totalStages: number;
  failureReason: string | null;
  recoveryHint: string | null;
  resumedFromCheckpointId: string | null;
  savedReportPath: string | null;
  attachToManifest: boolean;
  createdAt: string;
  updatedAt: string;
  stages: PipelineStageRecord[];
  checkpoints: JobCheckpointRecord[];
  controls: JobControlsAvailability;
}

export interface JobLogEntry {
  id: number;
  jobId: string;
  seq: number;
  stageIndex: number | null;
  level: string;
  category: string;
  message: string;
  timestamp: string;
}

export interface JobLogsPage {
  jobId: string;
  entries: JobLogEntry[];
  totalCount: number;
  offset: number;
  limit: number;
  hasMore: boolean;
}

export interface ReaWorkspaceStageInfo {
  stageKey: string;
  status: string;
  updatedUtc: string | null;
  detail: unknown;
}

export interface ReaWorkspaceCheckpoint {
  jobId: string;
  workspacePath: string;
  createdUtc: string | null;
  updatedUtc: string | null;
  stages: ReaWorkspaceStageInfo[];
  verifiedViaCli: boolean;
}

export interface CheckpointsBundle {
  antibitsCheckpoints: JobCheckpointRecord[];
  reaWorkspaces: ReaWorkspaceCheckpoint[];
  wslOnline: boolean;
  notes: string[];
}

export interface SubmitPipelineJobRequest {
  title?: string | null;
  operationIds: string[];
  mode: OperationSelectionMode;
  presetName: string | null;
  projectId: string | null;
  projectName: string | null;
  manifestPath: string | null;
  targetPath: string | null;
  targetInputKind: string | null;
  attachToProjectManifest: boolean;
  preApproved: boolean;
}

export type ActiveJobCloseAction = "cancel_all" | "interrupt_all";

export interface PrepareCloseResult {
  affectedJobIds: string[];
  checkpointsSaved: number;
  safeToClose: boolean;
  summary: string;
}
