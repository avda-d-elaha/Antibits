import type { ImportInputKind } from "@/types/ipc";

export type InputSyncStatus = "ok" | "changed" | "missing";

export interface ProjectInputRef {
  id: string;
  originalPath: string;
  normalizedPath: string;
  fileName: string;
  extension: string | null;
  inputKind: ImportInputKind;
  isDirectory: boolean;
  sizeBytes: number | null;
  readOnly: boolean;
  fingerprintSha256: string | null;
  modifiedAt: string | null;
  importedAt: string;
  status: InputSyncStatus;
  warnings: string[];
  exceedsRea260Limit: boolean;
}

export interface ProjectConfiguration {
  selectedEnvironment: string;
  notes: string;
  preferredWorkflowMode: string;
  preserveOriginalInputs: boolean;
}

export interface ExecutionHistoryRef {
  jobId: string;
  operation: string;
  status: string;
  startedAt: string;
  finishedAt: string | null;
}

export interface ArtifactRef {
  id: string;
  name: string;
  kind: string;
  path: string;
  createdAt: string;
}

export interface ReportRef {
  id: string;
  title: string;
  format: string;
  path: string;
  createdAt: string;
}

export interface CheckpointRef {
  id: string;
  label: string;
  stage: string;
  createdAt: string;
}

export interface ProjectManifest {
  schemaVersion: number;
  projectId: string;
  projectName: string;
  createdAt: string;
  lastOpenedAt: string;
  inputs: ProjectInputRef[];
  configuration: ProjectConfiguration;
  executionHistory: ExecutionHistoryRef[];
  artifacts: ArtifactRef[];
  reports: ReportRef[];
  checkpoints: CheckpointRef[];
}

export interface LoadedProject {
  manifest: ProjectManifest;
  manifestPath: string;
  diskMtimeMs: number | null;
  changedInputCount: number;
  missingInputCount: number;
  recommendedWorkflows: string[];
  recommendedNextAction: string;
  migratedFromVersion: number | null;
}

export interface RecentProjectRecord {
  id: string;
  name: string;
  manifestPath: string;
  inputType: string;
  lastOpenedAt: string;
  createdAt: string;
  manifestExists: boolean;
}

export interface DirectoryTreeEntry {
  name: string;
  path: string;
  isDirectory: boolean;
  sizeBytes: number | null;
  extension: string | null;
  readOnly: boolean;
  depth: number;
}

export interface DirectoryEnumerationResult {
  rootPath: string;
  entries: DirectoryTreeEntry[];
  truncated: boolean;
  cancelled: boolean;
  totalVisited: number;
  limit: number;
}

export interface SafeTextPreview {
  path: string;
  fileName: string;
  languageHint: string;
  content: string;
  lineCount: number;
  sizeBytes: number;
  truncated: boolean;
  readOnly: boolean;
}
