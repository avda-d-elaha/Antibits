export type InstallState = "installed" | "missing" | "unscanned";
export type HealthState = "working" | "degraded" | "broken" | "unverified";
export type IntegrationState =
  | "integrated"
  | "needs_configuration"
  | "not_integrated"
  | "unavailable";

export type ToolCategoryKey =
  | "core_infrastructure"
  | "analysis"
  | "development"
  | "compilation"
  | "diagnostics"
  | "testing"
  | "virtualization"
  | "ai_models"
  | "runtime_dependencies"
  | "utilities";

export type ToolEnvironmentKey =
  | "windows_host"
  | "wsl_ubuntu"
  | "windows_sandbox"
  | "host_embedded";

export interface GpuInfo {
  name: string;
  driverVersion: string | null;
  adapterRamMb: number | null;
}

export interface DriveInfo {
  mountPoint: string;
  freeGb: number;
  totalGb: number;
}

export interface WslDistroInfo {
  name: string;
  state: string;
  version: number;
  isDefault: boolean;
}

export interface OllamaModelInfo {
  name: string;
  sizeBytes: number;
  family: string | null;
  parameterSize: string | null;
  quantization: string | null;
}

export interface ReaInstallInfo {
  detected: boolean;
  controllerPath: string | null;
  controllerMode: string | null;
  enginePath: string | null;
  sandboxDir: string | null;
  sandboxManifestFound: boolean;
  notes: string[];
}

export interface SystemProfile {
  capturedAt: string;
  osName: string;
  osVersion: string;
  osArch: string;
  cpuBrand: string;
  cpuPhysicalCores: number;
  cpuLogicalThreads: number;
  gpus: GpuInfo[];
  totalMemoryMb: number;
  availableMemoryMb: number;
  drives: DriveInfo[];
  wslAvailable: boolean;
  wslDistros: WslDistroInfo[];
  virtualizationFirmwareEnabled: boolean | null;
  hypervisorPresent: boolean | null;
  windowsSandboxAvailable: boolean;
  reaInstallation: ReaInstallInfo;
  ollamaInstalled: boolean;
  ollamaReachable: boolean;
  ollamaVersion: string | null;
  ollamaEndpoint: string;
  ollamaModels: OllamaModelInfo[];
}

export interface ToolComponent {
  id: string;
  displayName: string;
  category: ToolCategoryKey;
  categoryLabel: string;
  description: string;
  currentVersion: string | null;
  supportedVersionRange: string;
  installationPath: string | null;
  environment: ToolEnvironmentKey;
  installationSource: string;
  installed: InstallState;
  working: HealthState;
  integrated: IntegrationState;
  requiredCapabilities: string[];
  dependencies: string[];
  lastVerifiedAt: string | null;
  failureInfo: string | null;
  estimatedStorageBytes: number;
  measuredStorageBytes: number | null;
  essential: boolean;
  optional: boolean;
  customPathOverride: string | null;
  integrationNote: string;
}

export type CapabilityStatus = "available" | "degraded" | "pending_bridge" | "unavailable";

export interface CapabilityMapping {
  id: string;
  name: string;
  description: string;
  status: CapabilityStatus;
  requiredToolIds: string[];
  missingToolIds: string[];
  phaseNote: string | null;
}

export interface DiscoveryProgressEvent {
  phase: string;
  step: number;
  totalSteps: number;
  label: string;
  detail: string;
  completed: boolean;
}

export type SetupMode = "recommended" | "custom" | "use_existing";

export interface SetupPlanItem {
  toolId: string;
  displayName: string;
  action: string;
  reason: string;
  downloadBytes: number;
  installBytes: number;
  compatible: boolean;
  incompatibilityReason: string | null;
  dependencies: string[];
}

export interface SetupPlan {
  mode: SetupMode;
  reusableCount: number;
  missingEssentialCount: number;
  selectedInstallCount: number;
  totalDownloadBytes: number;
  totalInstallBytes: number;
  items: SetupPlanItem[];
  unavailableFeatures: string[];
  warnings: string[];
  liveInstallationPhaseNote: string;
}

export interface VerificationSummary {
  verifiedComponents: string[];
  needsConfiguration: string[];
  needsRepair: string[];
  missingDependencies: string[];
  unavailableCapabilities: string[];
  verificationFailures: string[];
  canEnterWorkspace: boolean;
  summaryMessage: string;
}

export interface OnboardingState {
  completed: boolean;
  setupMode: SetupMode | null;
  selectedComponentIds: string[];
  completedAt: string | null;
  hasCachedDiscovery: boolean;
}

export interface CachedDiscoveryBundle {
  systemProfile: SystemProfile | null;
  tools: ToolComponent[];
  capabilities: CapabilityMapping[];
  verification: VerificationSummary | null;
  capturedAt: string | null;
}

export interface ToolDiagnosticReport {
  diagnosticId: string;
  generatedAt: string;
  tool: ToolComponent;
  dependentCapabilities: CapabilityMapping[];
  recommendedActions: string[];
}
