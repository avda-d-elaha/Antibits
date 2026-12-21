import type { BinarySimilarityReport } from "@/types/analysis";

export interface InstalledAppEntry {
  id: string;
  hive: string;
  registryKey: string;
  displayName: string;
  displayVersion: string | null;
  publisher: string | null;
  installLocation: string | null;
  estimatedSizeKb: number | null;
  installDate: string | null;
  uninstallRegistered: boolean;
}

export interface AppPathEntry {
  exeName: string;
  executablePath: string;
  searchPath: string | null;
}

export interface RegistryFootprintSnapshot {
  snapshotId: string;
  label: string;
  capturedAt: string;
  totalApps: number;
  totalAppPaths: number;
  sha256: string;
  apps: InstalledAppEntry[];
  appPaths: AppPathEntry[];
}

export interface RegistryFootprintSummary {
  snapshotId: string;
  label: string;
  appCount: number;
  sha256: string;
  createdAt: string;
}

export interface ModifiedAppDiff {
  displayName: string;
  registryKey: string;
  previousVersion: string | null;
  newVersion: string | null;
  previousLocation: string | null;
  newLocation: string | null;
}

export interface RegistryFootprintDiff {
  baselineId: string;
  baselineLabel: string;
  currentId: string;
  currentLabel: string;
  addedApps: InstalledAppEntry[];
  removedApps: InstalledAppEntry[];
  modifiedApps: ModifiedAppDiff[];
  addedAppPaths: AppPathEntry[];
  removedAppPaths: AppPathEntry[];
  summary: string;
}

export interface SandboxTraceSummary {
  sessionId: string;
  parsedFromPath: string;
  totalEvents: number;
  processesObserved: string[];
  filesRead: string[];
  filesWritten: string[];
  dllsLoaded: string[];
  registryKeysRead: string[];
  registryKeysWritten: string[];
  capturedAt: string;
}

export interface SandboxTraceSession {
  sessionId: string;
  targetPath: string;
  targetFileName: string;
  wsbPath: string;
  outputDir: string;
  status: string;
  networkDisabled: boolean;
  inputReadOnly: boolean;
  procmonStaged: boolean;
  fridaStaged: boolean;
  sandboxAvailable: boolean;
  summary: SandboxTraceSummary | null;
  createdAt: string;
  updatedAt: string;
}

export interface DifferentialTraceReport {
  baselineSessionId: string;
  comparisonSessionId: string;
  newFilesRead: string[];
  removedFilesRead: string[];
  newFilesWritten: string[];
  newDllsLoaded: string[];
  newRegistryRead: string[];
  newRegistryWritten: string[];
  sharedFilesCount: number;
  sharedRegistryCount: number;
  summary: string;
}

export interface GoldenTestCase {
  id: string;
  description: string;
  inputArgs: string[];
  expectedExitCode: number;
  expectedOutputContains: string[];
  status: string;
}

export interface CleanRoomSpec {
  specVersion: string;
  generatedAt: string;
  cleanRoomPolicyEnforced: boolean;
  originalFilesUntouched: boolean;
  targetFileName: string;
  originalPath: string;
  originalSha256: string;
  fileSize: number;
  binaryFormat: string;
  architecture: string;
  subsystem: string;
  isDll: boolean;
  shannonEntropy: number;
  packingAssessment: string;
  mitigationScore: number | null;
  imphashSha256: string | null;
  exportedSymbols: string[];
  importedDlls: string[];
  observedFilesRead: string[];
  observedFilesWritten: string[];
  observedRegistryKeys: string[];
  goldenTests: GoldenTestCase[];
  wall2AiPromptMarkdown: string;
  specMarkdown: string;
}

export interface CleanRoomBuildResult {
  buildId: string;
  language: string;
  compilerUsed: string;
  success: boolean;
  durationMs: number;
  outputBinaryPath: string | null;
  outputBinarySha256: string | null;
  compilerStdout: string;
  compilerStderr: string;
  equivalenceReport: BinarySimilarityReport | null;
  originalSha256VerifiedUnchanged: boolean;
  builtAt: string;
}

export interface CleanRoomWorkspaceRecord {
  workspaceId: string;
  name: string;
  originalTargetPath: string;
  originalSha256: string;
  workspaceDir: string;
  language: string;
  spec: CleanRoomSpec;
  generatedFiles: string[];
  lastBuild: CleanRoomBuildResult | null;
  createdAt: string;
  updatedAt: string;
}
