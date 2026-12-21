import type { SetupMode } from "@/types/discovery";

export type TrustedSourceProvider =
  | "winget"
  | "wsl_apt"
  | "os_feature"
  | "manual_official"
  | "host_embedded"
  | "never_auto_download";

export interface TrustedPackageSpec {
  toolId: string;
  provider: TrustedSourceProvider;
  providerLabel: string;
  packageId: string | null;
  publisher: string;
  officialHomepage: string;
  installScope: string;
  elevationRequired: boolean;
  elevationReason: string | null;
  supportsAutomatedInstall: boolean;
  integrityMechanism: string;
  manualCommandHint: string | null;
  policyNote: string;
}

export interface TrustedSourceMetadata {
  resolvedVersion: string | null;
  publisher: string | null;
  installerUrl: string | null;
  installerSha256: string | null;
  installerType: string | null;
  aptOrigin: string | null;
  sourceVerified: boolean;
  wslSudoNoninteractiveReady: boolean | null;
  probeNote: string;
}

export type DependencyActionType =
  | "reuse_existing"
  | "install_winget"
  | "install_wsl_apt"
  | "repair_integration"
  | "repair_override"
  | "manual_guidance"
  | "blocked_incompatible"
  | "skip";

export type DependencyRunStatus =
  | "planning"
  | "awaiting_approval"
  | "running"
  | "completed"
  | "partial_failure"
  | "failed"
  | "cancelled";

export type DependencyItemStatus =
  | "queued"
  | "preflight_checking"
  | "acquiring"
  | "verifying_integrity"
  | "installing"
  | "post_verifying"
  | "completed"
  | "skipped_already_verified"
  | "blocked_by_dependency"
  | "requires_elevation"
  | "manual_required"
  | "failed"
  | "cancelled"
  | "rolled_back";

export type IntegrityVerificationStatus =
  | "pending"
  | "verified_manifest_sha256"
  | "verified_authenticode"
  | "verified_apt_gpg"
  | "not_applicable"
  | "failed";

export interface DependencyPlanItem {
  stepIndex: number;
  toolId: string;
  displayName: string;
  environment: string;
  action: DependencyActionType;
  reason: string;
  sourceProvider: string;
  packageId: string | null;
  publisher: string;
  officialUrl: string;
  integrityMechanism: string;
  liveMetadata: TrustedSourceMetadata | null;
  downloadBytes: number;
  installBytes: number;
  elevationRequired: boolean;
  elevationReason: string | null;
  compatible: boolean;
  incompatibilityReason: string | null;
  dependencies: string[];
  manualCommandHint: string | null;
}

export interface DependencyPlanPreview {
  mode: SetupMode;
  generatedAt: string;
  reusableCount: number;
  actionableInstallCount: number;
  manualOrElevationCount: number;
  blockedCount: number;
  totalDownloadBytes: number;
  totalInstallBytes: number;
  availableDiskBytes: number;
  diskSpaceSufficient: boolean;
  elevationRequired: boolean;
  canExecute: boolean;
  localOnlyWarning: string | null;
  warnings: string[];
  items: DependencyPlanItem[];
}

export interface DependencyRunItem {
  itemId: string;
  runId: string;
  stepIndex: number;
  toolId: string;
  displayName: string;
  actionType: DependencyActionType;
  status: DependencyItemStatus;
  sourceProvider: string;
  packageId: string | null;
  officialUrl: string | null;
  expectedSha256: string | null;
  integrityStatus: IntegrityVerificationStatus;
  elevationRequired: boolean;
  elevationReason: string | null;
  downloadBytes: number;
  installBytes: number;
  startedAt: string | null;
  finishedAt: string | null;
  durationMs: number | null;
  message: string;
  failureReason: string | null;
  recoveryAction: string | null;
  rollbackPerformed: boolean;
  outputExcerpt: string | null;
}

export interface DependencyRunRecord {
  runId: string;
  operationKind: string;
  setupMode: SetupMode | null;
  status: DependencyRunStatus;
  requestedToolIds: string[];
  totalDownloadBytes: number;
  totalInstallBytes: number;
  availableDiskBytes: number;
  elevationRequired: boolean;
  completedCount: number;
  failedCount: number;
  skippedCount: number;
  summaryMessage: string;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
  items: DependencyRunItem[];
}

export interface DependencyProgressEvent {
  runId: string;
  toolId: string;
  displayName: string;
  stepIndex: number;
  totalSteps: number;
  status: DependencyItemStatus;
  integrityStatus: IntegrityVerificationStatus;
  message: string;
  completed: boolean;
}

export interface RepairCheckStep {
  name: string;
  passed: boolean;
  statusLabel: string;
  detail: string;
  actionTaken: string | null;
}

export interface RepairWorkflowResult {
  runId: string;
  toolId: string;
  displayName: string;
  overallStatus: DependencyRunStatus;
  staleOverrideCleared: boolean;
  authenticodeStatus: string | null;
  upstreamDependenciesHealthy: boolean;
  checks: RepairCheckStep[];
  recommendedActions: string[];
  summaryMessage: string;
  completedAt: string;
}

export interface FixPermissionRequest {
  toolId: string;
  displayName: string;
  actionLabel: string;
  sourceProvider: string;
  packageId: string | null;
  publisher: string;
  officialUrl: string;
  integrityMechanism: string;
  resolvedVersion: string | null;
  expectedSha256: string | null;
  estimatedDownloadBytes: number;
  elevationRequired: boolean;
  elevationReason: string | null;
  commandPreview: string;
}

export interface OneClickFixResult {
  fixId: string;
  toolId: string;
  displayName: string;
  fixed: boolean;
  requiresPermission: boolean;
  permissionRequest: FixPermissionRequest | null;
  previousWorking: string;
  previousIntegrated: string;
  newWorking: string;
  newIntegrated: string;
  actionsTaken: string[];
  checks: RepairCheckStep[];
  summaryMessage: string;
  recoveryHint: string | null;
  completedAt: string;
}

export interface BatchFixResult {
  attemptedCount: number;
  fixedCount: number;
  permissionNeededCount: number;
  results: OneClickFixResult[];
  summaryMessage: string;
}
