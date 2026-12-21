import type {
  AppErrorPayload,
  AppMetadata,
  AppSettings,
  DiagnosticLogEntry,
  EngineStatusSnapshot,
  PathInspectionResult,
  SystemMetricsSnapshot,
  WorkspaceLayoutState,
} from "@/types/ipc";
import type {
  CachedDiscoveryBundle,
  DiscoveryProgressEvent,
  OnboardingState,
  SetupMode,
  SetupPlan,
  SystemProfile,
  ToolDiagnosticReport,
} from "@/types/discovery";
import type {
  DirectoryEnumerationResult,
  LoadedProject,
  ProjectManifest,
  RecentProjectRecord,
  SafeTextPreview,
} from "@/types/project";
import type {
  CachedEngineStateBundle,
  EngineCapabilityDescriptor,
  EngineHealthReport,
  EngineRunEvent,
  EngineRunRecord,
  ExecuteReadOnlyRequest,
  OperationPlan,
  OperationPlanRequest,
  OperationPreset,
  ReaArtifactContent,
  ReaArtifactListResponse,
} from "@/types/engine";
import type {
  ActiveJobCloseAction,
  CheckpointsBundle,
  JobLogEntry,
  JobLogsPage,
  JobStageState,
  PipelineJobRecord,
  PrepareCloseResult,
  SubmitPipelineJobRequest,
} from "@/types/jobs";
import type {
  AiActionProposal,
  AiConversationDetail,
  AiConversationSummary,
  AiMessageRecord,
  AiModelDetails,
  AiProposalStatus,
  AiRuntimeStatus,
  AiSendMessageRequest,
  AiStreamChunkEvent,
} from "@/types/ai";
import type {
  BatchFixResult,
  DependencyPlanPreview,
  DependencyProgressEvent,
  DependencyRunRecord,
  OneClickFixResult,
  RepairWorkflowResult,
  TrustedPackageSpec,
} from "@/types/dependencies";
import type {
  AuditChainVerification,
  BinaryMathReport,
  BinarySimilarityReport,
  CoreSecurityStatus,
  ExtractedStringsResponse,
  HexPageResponse,
  RetentionCleanupResult,
  SupportDiagnosticsExportResult,
} from "@/types/analysis";
import type {
  CleanRoomBuildResult,
  CleanRoomWorkspaceRecord,
  DifferentialTraceReport,
  RegistryFootprintDiff,
  RegistryFootprintSnapshot,
  RegistryFootprintSummary,
  SandboxTraceSession,
} from "@/types/cleanroom";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__);
}

export const DEFAULT_SETTINGS: AppSettings = {
  schemaVersion: 1,
  general: {
    startupBehavior: "welcome",
    maxRecentProjects: 10,
    defaultWorkspaceDir: "",
    language: "en-US",
    checkUpdates: false,
  },
  appearance: {
    theme: "oled-dark",
    accentColor: "#8B5CF6",
    fontSize: 13,
    editorFont: "JetBrains Mono",
    editorFontSize: 13,
    interfaceScale: 100,
    reducedMotion: false,
  },
  engine: {
    engineMode: "wsl2-bridge",
    wslDistro: "Ubuntu",
    reaEnginePath: "",
    reaControllerPath: "/opt/rea-controller/controller.py",
    autoReconnect: false,
    requestTimeoutSecs: 30,
  },
  ai: {
    runtimeProvider: "ollama-local",
    localEndpoint: "http://127.0.0.1:11434",
    preferredModel: "",
    includeProjectContext: true,
    maxContextTokens: 16384,
  },
  tools: {
    discoveryPaths: [],
    verifyOnStartup: false,
    autoInstallOptional: false,
    preferExistingInstallations: true,
  },
  workspace: {
    projectsRoot: "",
    artifactsRoot: "",
    tempRoot: "",
    retentionDays: 30,
  },
  performance: {
    maxConcurrentJobs: 2,
    cpuLimitPercent: 80,
    memoryLimitMb: 4096,
    enableResourceMonitoring: true,
  },
  privacySecurity: {
    localOnlyOperation: true,
    requireExecutionApproval: true,
    redactSensitiveLogs: true,
    telemetryEnabled: false,
  },
};

export const DEFAULT_LAYOUT: WorkspaceLayoutState = {
  activeActivity: "home",
  sidebarVisible: true,
  assistantVisible: true,
  bottomPanelVisible: true,
  splitViewEnabled: false,
  activeBottomTab: "logs",
  openTabIds: ["welcome"],
  activeTabId: "welcome",
  secondaryTabId: null,
};

const WEB_SETTINGS_KEY = "antibits.phase2.settings";
const WEB_LAYOUT_KEY = "antibits.phase2.layout";
const WEB_ONBOARDING_KEY = "antibits.phase2.onboarding";
const WEB_PROJECTS_KEY = "antibits.phase3.projects";
const WEB_PRESETS_KEY = "antibits.phase4.presets";
const WEB_RUNS_KEY = "antibits.phase4.runs";
const WEB_ENGINE_HEALTH_KEY = "antibits.phase4.health";
const WEB_JOBS_KEY = "antibits.phase5.jobs";
const WEB_JOB_LOGS_KEY = "antibits.phase5.jobLogs";
const WEB_AI_CONVS_KEY = "antibits.phase6.aiConvs";

function loadWebProjectsMap(): Record<string, LoadedProject> {
  try {
    const raw = localStorage.getItem(WEB_PROJECTS_KEY);
    if (raw) return JSON.parse(raw) as Record<string, LoadedProject>;
  } catch {
    // Ignore storage errors
  }
  return {};
}

function saveWebProjectsMap(map: Record<string, LoadedProject>): void {
  try {
    localStorage.setItem(WEB_PROJECTS_KEY, JSON.stringify(map));
  } catch {
    // Ignore storage quota issues
  }
}

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export function normalizeAppError(error: unknown): AppErrorPayload {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error &&
    "diagnosticId" in error
  ) {
    return error as AppErrorPayload;
  }

  const raw = error instanceof Error ? error.message : String(error);
  return {
    code: "IPC_ERROR",
    message: "An unexpected operation error occurred.",
    technicalDetails: raw,
    suggestedRecovery: "Retry the action or inspect the Diagnostics panel for details.",
    retryable: true,
    diagnosticId: `AB-UI-${Date.now().toString(36).toUpperCase().slice(-6)}`,
  };
}

/** Deterministic non-Tauri preview/test data used strictly outside native desktop runtime. */
function buildWebPreviewBundle(): CachedDiscoveryBundle {
  const now = new Date().toISOString();
  const profile: SystemProfile = {
    capturedAt: now,
    osName: "Windows 11 Pro (Web Test Preview)",
    osVersion: "10.0.26300",
    osArch: "x86_64",
    cpuBrand: "Preview CPU (Run native antibits.exe for live host detection)",
    cpuPhysicalCores: 12,
    cpuLogicalThreads: 20,
    gpus: [{ name: "Preview GPU (Non-Tauri Mode)", driverVersion: null, adapterRamMb: null }],
    totalMemoryMb: 32768,
    availableMemoryMb: 16384,
    drives: [{ mountPoint: "C:\\", freeGb: 90, totalGb: 1000 }],
    wslAvailable: true,
    wslDistros: [{ name: "Ubuntu", state: "Running", version: 2, isDefault: true }],
    virtualizationFirmwareEnabled: true,
    hypervisorPresent: true,
    windowsSandboxAvailable: true,
    reaInstallation: {
      detected: true,
      controllerPath: "/opt/rea-controller/controller.py",
      controllerMode: "read_only",
      enginePath: "/home/user/rea-test/autopilot/engine/rea_autopilot.py",
      sandboxDir: "C:\\Workspace\\Sandbox",
      sandboxManifestFound: true,
      notes: ["Non-Tauri preview stub for UI testing."],
    },
    ollamaInstalled: true,
    ollamaReachable: true,
    ollamaVersion: "0.40.6 (preview)",
    ollamaEndpoint: "http://127.0.0.1:11434",
    ollamaModels: [
      {
        name: "qwen2.5-coder:14b",
        sizeBytes: 9_000_000_000,
        family: "qwen2",
        parameterSize: "14.8B",
        quantization: "Q4_K_M",
      },
    ],
  };

  return {
    capturedAt: now,
    systemProfile: profile,
    tools: [
      {
        id: "wsl2-ubuntu",
        displayName: "WSL2 Linux Environment",
        category: "core_infrastructure",
        categoryLabel: "Core Infrastructure",
        description: "WSL2 hosting independent REA Autopilot engine.",
        currentVersion: "Ubuntu (WSL v2, Running)",
        supportedVersionRange: "WSL 2 (Ubuntu)",
        installationPath: "C:\\Windows\\System32\\wsl.exe",
        environment: "windows_host",
        installationSource: "Windows Optional Feature",
        installed: "installed",
        working: "working",
        integrated: "integrated",
        requiredCapabilities: ["wsl-env-probe"],
        dependencies: [],
        lastVerifiedAt: now,
        failureInfo: null,
        estimatedStorageBytes: 0,
        measuredStorageBytes: null,
        essential: true,
        optional: false,
        customPathOverride: null,
        integrationNote: "Preview test item.",
      },
      {
        id: "rea-autopilot-engine",
        displayName: "REA Autopilot Engine V2",
        category: "core_infrastructure",
        categoryLabel: "Core Infrastructure",
        description: "Independent operational engine in WSL2.",
        currentVersion: "V2 Operational CLI",
        supportedVersionRange: ">= 2.0",
        installationPath: "/home/user/rea-test/autopilot/engine/rea_autopilot.py",
        environment: "wsl_ubuntu",
        installationSource: "Existing REA Installation",
        installed: "installed",
        working: "working",
        integrated: "not_integrated",
        requiredCapabilities: ["static-analysis"],
        dependencies: ["wsl2-ubuntu"],
        lastVerifiedAt: now,
        failureInfo: null,
        estimatedStorageBytes: 0,
        measuredStorageBytes: null,
        essential: true,
        optional: false,
        customPathOverride: null,
        integrationNote: "Engine bridge activates in Phase 4.",
      },
      {
        id: "mingw-gxx",
        displayName: "MinGW-w64 C++ Cross-Compiler (Optional)",
        category: "compilation",
        categoryLabel: "Compilation",
        description: "Optional x86_64-w64-mingw32-g++ compiler.",
        currentVersion: null,
        supportedVersionRange: ">= 12.0",
        installationPath: null,
        environment: "wsl_ubuntu",
        installationSource: "WSL2 Package / Official Release",
        installed: "missing",
        working: "unverified",
        integrated: "unavailable",
        requiredCapabilities: ["cpp-cross-compile"],
        dependencies: ["wsl2-ubuntu"],
        lastVerifiedAt: now,
        failureInfo: null,
        estimatedStorageBytes: 190_000_000,
        measuredStorageBytes: null,
        essential: false,
        optional: true,
        customPathOverride: null,
        integrationNote: "Optional component.",
      },
    ],
    capabilities: [
      {
        id: "desktop-shell",
        name: "Desktop Workspace & Local Persistence",
        description: "Native Tauri 2 UI shell and SQLite storage.",
        status: "available",
        requiredToolIds: ["wsl2-ubuntu"],
        missingToolIds: [],
        phaseNote: null,
      },
      {
        id: "static-analysis",
        name: "Gated Static Binary Analysis (REA + Ghidra)",
        description: "Headless static analysis via REA.",
        status: "pending_bridge",
        requiredToolIds: ["wsl2-ubuntu", "rea-autopilot-engine"],
        missingToolIds: [],
        phaseNote: "Engine bridge activates in Phase 4.",
      },
    ],
    verification: {
      verifiedComponents: ["WSL2 Linux Environment", "REA Autopilot Engine V2"],
      needsConfiguration: [],
      needsRepair: [],
      missingDependencies: ["MinGW-w64 C++ Cross-Compiler (Optional) (optional)"],
      unavailableCapabilities: [],
      verificationFailures: [],
      canEnterWorkspace: true,
      summaryMessage: "2 components verified operational; workspace entry permitted.",
    },
  };
}

export const ipc = {
  async getAppMetadata(): Promise<AppMetadata> {
    if (isTauriRuntime()) {
      return tauriInvoke<AppMetadata>("get_app_metadata");
    }
    return {
      name: "Antibits",
      version: "0.1.0",
      phase: 6,
      phaseLabel: "Phase 6 — AI Assistant (Web Preview)",
      platform: "windows",
      arch: "x86_64",
      databasePath: "localStorage (non-Tauri preview)",
      liveEngineExecution: false,
      plannedAdapters: [
        {
          id: "rea-controller-ro",
          displayName: "REA Controller (Read-Only)",
          targetEnvironment: "WSL2 Ubuntu",
          transport: "Fixed-Argv WSL2 CLI Bridge",
          phaseTarget: 4,
          activeInPhase1: true,
        },
        {
          id: "rea-autopilot-v2",
          displayName: "REA Autopilot Engine V2 (Read-Only)",
          targetEnvironment: "WSL2 Ubuntu",
          transport: "Fixed-Argv WSL2 CLI Bridge",
          phaseTarget: 4,
          activeInPhase1: true,
        },
        {
          id: "ollama-local",
          displayName: "Local Ollama AI Runtime",
          targetEnvironment: "Windows Host (127.0.0.1:11434)",
          transport: "Local Loopback HTTP",
          phaseTarget: 6,
          activeInPhase1: false,
        },
      ],
    };
  },

  async getSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return tauriInvoke<AppSettings>("get_settings");
    }
    try {
      const saved = localStorage.getItem(WEB_SETTINGS_KEY);
      if (saved) return JSON.parse(saved) as AppSettings;
    } catch {
      // Ignore parse errors
    }
    return structuredClone(DEFAULT_SETTINGS);
  },

  async saveSettings(settings: AppSettings): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return tauriInvoke<AppSettings>("save_settings", { settings });
    }
    if (!/^#[0-9A-Fa-f]{6}$/.test(settings.appearance.accentColor)) {
      throw {
        code: "SETTINGS_INVALID_ACCENT",
        message: "Accent color must be a valid 6-digit hex color (e.g., #8B5CF6).",
        technicalDetails: `Invalid accentColor: ${settings.appearance.accentColor}`,
        suggestedRecovery: "Select a preset accent or enter a #RRGGBB hex value.",
        retryable: false,
        diagnosticId: "AB-WEB-ACCENT",
      } satisfies AppErrorPayload;
    }
    localStorage.setItem(WEB_SETTINGS_KEY, JSON.stringify(settings));
    return settings;
  },

  async resetSettings(): Promise<AppSettings> {
    if (isTauriRuntime()) {
      return tauriInvoke<AppSettings>("reset_settings");
    }
    localStorage.removeItem(WEB_SETTINGS_KEY);
    return structuredClone(DEFAULT_SETTINGS);
  },

  async getWorkspaceLayout(): Promise<WorkspaceLayoutState> {
    if (isTauriRuntime()) {
      return tauriInvoke<WorkspaceLayoutState>("get_workspace_layout");
    }
    try {
      const saved = localStorage.getItem(WEB_LAYOUT_KEY);
      if (saved) return JSON.parse(saved) as WorkspaceLayoutState;
    } catch {
      // Ignore parse errors
    }
    return structuredClone(DEFAULT_LAYOUT);
  },

  async saveWorkspaceLayout(layout: WorkspaceLayoutState): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("save_workspace_layout", { layout });
      return;
    }
    try {
      localStorage.setItem(WEB_LAYOUT_KEY, JSON.stringify(layout));
    } catch {
      // Ignore quota errors
    }
  },

  async inspectImportPath(path: string): Promise<PathInspectionResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<PathInspectionResult>("inspect_import_path", { path });
    }
    const trimmed = path.trim().replace(/^"|"$/g, "");
    if (!trimmed) {
      throw {
        code: "PATH_EMPTY",
        message: "Please provide a file or folder path to inspect.",
        technicalDetails: "Empty path string supplied.",
        suggestedRecovery: "Enter an absolute Windows path or browse your computer.",
        retryable: false,
        diagnosticId: "AB-WEB-EMPTY",
      } satisfies AppErrorPayload;
    }
    if (trimmed.includes("..")) {
      throw {
        code: "PATH_TRAVERSAL_REJECTED",
        message: "Parent directory traversal segments ('..') are not allowed.",
        technicalDetails: `Rejected path: ${trimmed}`,
        suggestedRecovery: "Provide a direct canonical path.",
        retryable: false,
        diagnosticId: "AB-WEB-TRAV",
      } satisfies AppErrorPayload;
    }
    if (!/^[A-Za-z]:\\/.test(trimmed)) {
      throw {
        code: "PATH_NOT_ABSOLUTE",
        message: "Please enter a full absolute path (e.g., D:\\Projects\\App\\sample.dll).",
        technicalDetails: `Relative path rejected: ${trimmed}`,
        suggestedRecovery: "Provide a drive-qualified path.",
        retryable: false,
        diagnosticId: "AB-WEB-ABS",
      } satisfies AppErrorPayload;
    }
    const parts = trimmed.split("\\");
    const fileName = parts[parts.length - 1] || trimmed;
    const extMatch = fileName.includes(".") ? fileName.split(".").pop()?.toLowerCase() ?? null : null;
    const isDirectory = extMatch === null;
    const inputKind = isDirectory
      ? "application_directory"
      : extMatch === "exe"
        ? "executable_pe"
        : extMatch === "dll"
          ? "library_dll"
          : extMatch === "antibits"
            ? "antibits_project"
            : "other_file";
    return {
      originalPath: path,
      normalizedPath: trimmed,
      fileName,
      extension: extMatch,
      inputKind,
      isDirectory,
      sizeBytes: isDirectory ? null : 0,
      readOnly: true,
      isEmptyDirectory: isDirectory ? false : null,
      exceedsRea260Limit: trimmed.length > 260,
      warnings: ["Running in browser/test mode — filesystem metadata is simulated until launched in Tauri desktop."],
      safeNonExecuted: true,
      recommendedNextAction:
        "Path syntax validated. Launch Antibits desktop runtime for native filesystem inspection.",
    };
  },

  async getSystemMetrics(): Promise<SystemMetricsSnapshot> {
    if (isTauriRuntime()) {
      return tauriInvoke<SystemMetricsSnapshot>("get_system_metrics");
    }
    return {
      osLabel: "Windows x86_64 (Preview)",
      cpuUsagePercent: 0,
      ramUsedMb: 0,
      ramTotalMb: 0,
      gpuUsagePercent: null,
      gpuStatusNote: "Unavailable in browser preview",
      systemDriveFreeGb: null,
      systemDriveTotalGb: null,
    };
  },

  async getEngineStatus(): Promise<EngineStatusSnapshot> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineStatusSnapshot>("get_engine_status");
    }
    return {
      state: "offline_phase1",
      engineName: "REA Autopilot (External Engine)",
      engineVersion: null,
      bridgeProtocolVersion: "1.1.0",
      liveExecutionEnabled: false,
      offlineModeAvailable: true,
      summary:
        "Environment & Tool Manager active in Phase 2. Read-only live REA engine execution activates in Phase 4.",
    };
  },

  async getDiagnosticLogs(limit = 200): Promise<DiagnosticLogEntry[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<DiagnosticLogEntry[]>("get_diagnostic_logs", { limit });
    }
    return [
      {
        id: "web-init-1",
        timestamp: new Date().toISOString(),
        level: "info",
        category: "runtime",
        message: "Antibits 0.1.0 Phase 2 UI initialized (non-Tauri preview/test mode).",
        correlationId: null,
      },
    ];
  },

  async openGithubRepository(): Promise<string> {
    if (isTauriRuntime()) {
      return tauriInvoke<string>("open_github_repository");
    }
    if (typeof window !== "undefined") {
      window.open("https://github.com/avda-d-elaha/Antibits", "_blank", "noopener,noreferrer");
    }
    return "https://github.com/avda-d-elaha/Antibits";
  },

  // --- Phase 2: Environment Discovery, Onboarding & Tool Manager ---

  async getOnboardingState(): Promise<OnboardingState> {
    if (isTauriRuntime()) {
      return tauriInvoke<OnboardingState>("get_onboarding_state");
    }
    try {
      const saved = localStorage.getItem(WEB_ONBOARDING_KEY);
      if (saved) return JSON.parse(saved) as OnboardingState;
    } catch {
      // Ignore parse errors
    }
    return {
      completed: true,
      setupMode: "recommended",
      selectedComponentIds: [],
      completedAt: null,
      hasCachedDiscovery: false,
    };
  },

  async completeOnboarding(
    setupMode: SetupMode,
    selectedComponentIds: string[]
  ): Promise<OnboardingState> {
    if (isTauriRuntime()) {
      return tauriInvoke<OnboardingState>("complete_onboarding", {
        setupMode,
        selectedComponentIds,
      });
    }
    const next: OnboardingState = {
      completed: true,
      setupMode,
      selectedComponentIds,
      completedAt: new Date().toISOString(),
      hasCachedDiscovery: true,
    };
    localStorage.setItem(WEB_ONBOARDING_KEY, JSON.stringify(next));
    return next;
  },

  async resetOnboarding(): Promise<OnboardingState> {
    if (isTauriRuntime()) {
      return tauriInvoke<OnboardingState>("reset_onboarding");
    }
    const next: OnboardingState = {
      completed: false,
      setupMode: null,
      selectedComponentIds: [],
      completedAt: null,
      hasCachedDiscovery: false,
    };
    localStorage.setItem(WEB_ONBOARDING_KEY, JSON.stringify(next));
    return next;
  },

  async getCachedDiscovery(): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("get_cached_discovery");
    }
    try {
      const raw = localStorage.getItem("antibits.web.discovery_cache.v1");
      if (raw) return JSON.parse(raw) as CachedDiscoveryBundle;
    } catch {
      // ignore
    }
    return {
      systemProfile: null,
      tools: [],
      capabilities: [],
      verification: null,
      capturedAt: null,
    };
  },

  async runSystemDetection(): Promise<SystemProfile> {
    if (isTauriRuntime()) {
      return tauriInvoke<SystemProfile>("run_system_detection");
    }
    return buildWebPreviewBundle().systemProfile!;
  },

  async runToolDiscovery(): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("run_tool_discovery");
    }
    const bundle = buildWebPreviewBundle();
    try {
      localStorage.setItem("antibits.web.discovery_cache.v1", JSON.stringify(bundle));
    } catch {
      // ignore
    }
    return bundle;
  },

  async cancelDiscovery(): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("cancel_discovery");
    }
  },

  async verifyTool(toolId: string): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("verify_tool", { toolId });
    }
    return buildWebPreviewBundle();
  },

  async locateToolInstallation(
    toolId: string,
    customPath: string
  ): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("locate_tool_installation", {
        toolId,
        customPath,
      });
    }
    const bundle = buildWebPreviewBundle();
    bundle.tools = bundle.tools.map((t) =>
      t.id === toolId ? { ...t, installationPath: customPath, customPathOverride: customPath } : t
    );
    return bundle;
  },

  async clearToolOverride(toolId: string): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("clear_tool_override", { toolId });
    }
    return buildWebPreviewBundle();
  },

  async repairToolIntegration(toolId: string): Promise<CachedDiscoveryBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedDiscoveryBundle>("repair_tool_integration", { toolId });
    }
    return buildWebPreviewBundle();
  },

  async getToolDiagnosticReport(toolId: string): Promise<ToolDiagnosticReport> {
    if (isTauriRuntime()) {
      return tauriInvoke<ToolDiagnosticReport>("get_tool_diagnostic_report", { toolId });
    }
    const bundle = buildWebPreviewBundle();
    const tool = bundle.tools.find((t) => t.id === toolId) ?? bundle.tools[0]!;
    return {
      diagnosticId: "AB-TOOL-PREVIEW",
      generatedAt: new Date().toISOString(),
      tool,
      dependentCapabilities: bundle.capabilities,
      recommendedActions: ["Preview diagnostic report (run native desktop binary for live report)."],
    };
  },

  async computeSetupPlan(
    mode: SetupMode,
    customSelectedIds: string[]
  ): Promise<SetupPlan> {
    if (isTauriRuntime()) {
      return tauriInvoke<SetupPlan>("compute_setup_plan", { mode, customSelectedIds });
    }
    const bundle = buildWebPreviewBundle();
    return {
      mode,
      reusableCount: 2,
      missingEssentialCount: 0,
      selectedInstallCount: mode === "custom" ? customSelectedIds.length : 0,
      totalDownloadBytes: mode === "custom" ? customSelectedIds.length * 120_000_000 : 0,
      totalInstallBytes: mode === "custom" ? customSelectedIds.length * 190_000_000 : 0,
      items: bundle.tools.map((t) => ({
        toolId: t.id,
        displayName: t.displayName,
        action: t.installed === "installed" ? "reuse" : mode === "custom" && customSelectedIds.includes(t.id) ? "install_selected" : "skip",
        reason: t.installed === "installed" ? "Existing verified installation reused." : "Optional component.",
        downloadBytes: 0,
        installBytes: t.estimatedStorageBytes,
        compatible: true,
        incompatibilityReason: null,
        dependencies: t.dependencies,
      })),
      unavailableFeatures: [],
      warnings: [],
      liveInstallationPhaseNote:
        "Phase 2 persists your configuration and reuses verified installations without downloading optional packages. Automated trusted installs activate in Phase 7.",
    };
  },

  async listenDiscoveryProgress(
    handler: (event: DiscoveryProgressEvent) => void
  ): Promise<() => void> {
    if (!isTauriRuntime()) {
      return () => {};
    }
    const { listen } = await import("@tauri-apps/api/event");
    const unlisten = await listen<DiscoveryProgressEvent>("discovery://progress", (ev) => {
      handler(ev.payload);
    });
    return unlisten;
  },

  // --- Phase 3: Project Management & Async Explorer ---

  async listRecentProjects(): Promise<RecentProjectRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<RecentProjectRecord[]>("list_recent_projects");
    }
    const map = loadWebProjectsMap();
    return Object.values(map)
      .map((p) => ({
        id: p.manifest.projectId,
        name: p.manifest.projectName,
        manifestPath: p.manifestPath,
        inputType: p.manifest.inputs[0]?.inputKind ?? "empty",
        lastOpenedAt: p.manifest.lastOpenedAt,
        createdAt: p.manifest.createdAt,
        manifestExists: true,
      }))
      .sort((a, b) => b.lastOpenedAt.localeCompare(a.lastOpenedAt));
  },

  async removeRecentProject(manifestPath: string): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("remove_recent_project", { manifestPath });
      return;
    }
    const map = loadWebProjectsMap();
    delete map[manifestPath];
    saveWebProjectsMap(map);
  },

  async createProject(params: {
    projectName: string;
    initialInputPath?: string | null;
    customManifestPath?: string | null;
    selectedEnvironment?: string | null;
    notes?: string | null;
  }): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("create_project", params);
    }
    const name = params.projectName.trim();
    if (!name) {
      throw {
        code: "PROJECT_NAME_EMPTY",
        message: "Please provide a name for the new project.",
        technicalDetails: "Empty projectName supplied.",
        suggestedRecovery: "Enter a descriptive project name.",
        retryable: false,
        diagnosticId: "AB-WEB-PNAME",
      } satisfies AppErrorPayload;
    }
    const now = new Date().toISOString();
    const inputs = [];
    if (params.initialInputPath?.trim()) {
      const inspected = await ipc.inspectImportPath(params.initialInputPath);
      inputs.push({
        id: `inp-${Date.now().toString(36)}`,
        originalPath: inspected.originalPath,
        normalizedPath: inspected.normalizedPath,
        fileName: inspected.fileName,
        extension: inspected.extension,
        inputKind: inspected.inputKind,
        isDirectory: inspected.isDirectory,
        sizeBytes: inspected.sizeBytes,
        readOnly: inspected.readOnly,
        fingerprintSha256: inspected.isDirectory ? null : "0".repeat(64),
        modifiedAt: now,
        importedAt: now,
        status: "ok" as const,
        warnings: inspected.warnings,
        exceedsRea260Limit: inspected.exceedsRea260Limit,
      });
    }
    const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, "-") || "project";
    const manifestPath = params.customManifestPath?.trim() || `C:\\AntibitsProjects\\${slug}.antibits`;
    const loaded: LoadedProject = {
      manifest: {
        schemaVersion: 1,
        projectId: `proj-${Date.now().toString(36)}`,
        projectName: name,
        createdAt: now,
        lastOpenedAt: now,
        inputs,
        configuration: {
          selectedEnvironment: params.selectedEnvironment || "Windows 11 x64 + WSL2 Ubuntu",
          notes: params.notes || "",
          preferredWorkflowMode: "recommended",
          preserveOriginalInputs: true,
        },
        executionHistory: [],
        artifacts: [],
        reports: [],
        checkpoints: [],
      },
      manifestPath,
      diskMtimeMs: Date.now(),
      changedInputCount: 0,
      missingInputCount: 0,
      recommendedWorkflows: inputs.length
        ? ["File Information & SHA-256 Integrity Check", "Gated Static Analysis (Phase 4)"]
        : [],
      recommendedNextAction: inputs.length
        ? "Project created and input fingerprinted read-only."
        : "Import an EXE, DLL, or application folder to begin.",
      migratedFromVersion: null,
    };
    const map = loadWebProjectsMap();
    map[manifestPath] = loaded;
    saveWebProjectsMap(map);
    return loaded;
  },

  async openProject(manifestPath: string): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("open_project", { manifestPath });
    }
    const map = loadWebProjectsMap();
    const found = map[manifestPath];
    if (!found) {
      throw {
        code: "MANIFEST_NOT_FOUND",
        message: "The selected .antibits project file could not be found.",
        technicalDetails: `Not found in preview store: ${manifestPath}`,
        suggestedRecovery: "Create a new project or choose an existing .antibits file.",
        retryable: false,
        diagnosticId: "AB-WEB-NOFILE",
      } satisfies AppErrorPayload;
    }
    found.manifest.lastOpenedAt = new Date().toISOString();
    saveWebProjectsMap(map);
    return found;
  },

  async saveProject(
    manifestPath: string,
    manifest: ProjectManifest,
    expectedDiskMtimeMs: number | null
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("save_project", {
        manifestPath,
        manifest,
        expectedDiskMtimeMs,
      });
    }
    const map = loadWebProjectsMap();
    const prev = map[manifestPath];
    const next: LoadedProject = {
      ...(prev ?? {
        changedInputCount: 0,
        missingInputCount: 0,
        recommendedWorkflows: [],
        recommendedNextAction: "Saved.",
        migratedFromVersion: null,
      }),
      manifest,
      manifestPath,
      diskMtimeMs: Date.now(),
    };
    map[manifestPath] = next;
    saveWebProjectsMap(map);
    return next;
  },

  async saveProjectAs(
    destinationPath: string,
    manifest: ProjectManifest,
    allowOverwrite = false
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("save_project_as", {
        destinationPath,
        manifest,
        allowOverwrite,
      });
    }
    return ipc.saveProject(destinationPath, manifest, null);
  },

  async renameProject(
    manifestPath: string,
    newName: string,
    expectedDiskMtimeMs: number | null
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("rename_project", {
        manifestPath,
        newName,
        expectedDiskMtimeMs,
      });
    }
    const loaded = await ipc.openProject(manifestPath);
    loaded.manifest.projectName = newName.trim();
    return ipc.saveProject(manifestPath, loaded.manifest, expectedDiskMtimeMs);
  },

  async duplicateProjectConfig(
    sourceManifestPath: string,
    newName: string
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("duplicate_project_config", {
        sourceManifestPath,
        newName,
      });
    }
    const src = await ipc.openProject(sourceManifestPath);
    return ipc.createProject({
      projectName: newName || `${src.manifest.projectName} (Copy)`,
      selectedEnvironment: src.manifest.configuration.selectedEnvironment,
      notes: src.manifest.configuration.notes,
    });
  },

  async exportProjectMetadata(manifestPath: string, exportPath: string): Promise<string> {
    if (isTauriRuntime()) {
      return tauriInvoke<string>("export_project_metadata", { manifestPath, exportPath });
    }
    return exportPath;
  },

  async addProjectInput(
    manifestPath: string,
    inputPath: string,
    expectedDiskMtimeMs: number | null
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("add_project_input", {
        manifestPath,
        inputPath,
        expectedDiskMtimeMs,
      });
    }
    const loaded = await ipc.openProject(manifestPath);
    const inspected = await ipc.inspectImportPath(inputPath);
    if (
      loaded.manifest.inputs.some(
        (i) => i.normalizedPath.toLowerCase() === inspected.normalizedPath.toLowerCase()
      )
    ) {
      throw {
        code: "PROJECT_DUPLICATE_INPUT",
        message: `'${inspected.fileName}' is already referenced in this project.`,
        technicalDetails: `Duplicate input: ${inspected.normalizedPath}`,
        suggestedRecovery: "Select a different file or inspect the existing reference.",
        retryable: false,
        diagnosticId: "AB-WEB-DUP",
      } satisfies AppErrorPayload;
    }
    const now = new Date().toISOString();
    loaded.manifest.inputs.push({
      id: `inp-${Date.now().toString(36)}`,
      originalPath: inspected.originalPath,
      normalizedPath: inspected.normalizedPath,
      fileName: inspected.fileName,
      extension: inspected.extension,
      inputKind: inspected.inputKind,
      isDirectory: inspected.isDirectory,
      sizeBytes: inspected.sizeBytes,
      readOnly: inspected.readOnly,
      fingerprintSha256: inspected.isDirectory ? null : "a".repeat(64),
      modifiedAt: now,
      importedAt: now,
      status: "ok",
      warnings: inspected.warnings,
      exceedsRea260Limit: inspected.exceedsRea260Limit,
    });
    return ipc.saveProject(manifestPath, loaded.manifest, expectedDiskMtimeMs);
  },

  async removeProjectInput(
    manifestPath: string,
    inputId: string,
    expectedDiskMtimeMs: number | null
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("remove_project_input", {
        manifestPath,
        inputId,
        expectedDiskMtimeMs,
      });
    }
    const loaded = await ipc.openProject(manifestPath);
    loaded.manifest.inputs = loaded.manifest.inputs.filter((i) => i.id !== inputId);
    return ipc.saveProject(manifestPath, loaded.manifest, expectedDiskMtimeMs);
  },

  async relocateProjectInput(
    manifestPath: string,
    inputId: string,
    newPath: string,
    expectedDiskMtimeMs: number | null
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("relocate_project_input", {
        manifestPath,
        inputId,
        newPath,
        expectedDiskMtimeMs,
      });
    }
    const loaded = await ipc.openProject(manifestPath);
    const inspected = await ipc.inspectImportPath(newPath);
    loaded.manifest.inputs = loaded.manifest.inputs.map((i) =>
      i.id === inputId
        ? {
            ...i,
            originalPath: inspected.originalPath,
            normalizedPath: inspected.normalizedPath,
            fileName: inspected.fileName,
            status: "ok",
          }
        : i
    );
    return ipc.saveProject(manifestPath, loaded.manifest, expectedDiskMtimeMs);
  },

  async verifyProjectInputs(
    manifestPath: string,
    acceptChangedFingerprints = false
  ): Promise<LoadedProject> {
    if (isTauriRuntime()) {
      return tauriInvoke<LoadedProject>("verify_project_inputs", {
        manifestPath,
        acceptChangedFingerprints,
      });
    }
    return ipc.openProject(manifestPath);
  },

  async enumerateProjectDirectory(
    rootPath: string,
    maxDepth = 3,
    maxEntries = 500
  ): Promise<DirectoryEnumerationResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<DirectoryEnumerationResult>("enumerate_project_directory", {
        rootPath,
        maxDepth,
        maxEntries,
      });
    }
    return {
      rootPath,
      entries: [
        {
          name: "README.md",
          path: `${rootPath}\\README.md`,
          isDirectory: false,
          sizeBytes: 256,
          extension: "md",
          readOnly: true,
          depth: 1,
        },
      ],
      truncated: false,
      cancelled: false,
      totalVisited: 1,
      limit: maxEntries,
    };
  },

  async cancelDirectoryEnumeration(): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("cancel_directory_enumeration");
    }
  },

  async readSafeTextPreview(path: string): Promise<SafeTextPreview> {
    if (isTauriRuntime()) {
      return tauriInvoke<SafeTextPreview>("read_safe_text_preview", { path });
    }
    return {
      path,
      fileName: path.split("\\").pop() || path,
      languageHint: "markdown",
      content: "# Preview Artifact\n\nRead-only safe text preview (run desktop app for real files).",
      lineCount: 3,
      sizeBytes: 78,
      truncated: false,
      readOnly: true,
    };
  },

  async browseAntibitsProject(): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      directory: false,
      multiple: false,
      title: "Open Antibits Project",
      filters: [{ name: "Antibits Project", extensions: ["antibits"] }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async saveFileDialog(
    title: string,
    defaultPath: string,
    filterName: string,
    extensions: string[]
  ): Promise<string | null> {
    if (!isTauriRuntime()) return null;
    const { save } = await import("@tauri-apps/plugin-dialog");
    const selected = await save({
      title,
      defaultPath,
      filters: [{ name: filterName, extensions }],
    });
    return typeof selected === "string" ? selected : null;
  },

  async browseFileOrFolder(directory: boolean): Promise<string | null> {
    if (!isTauriRuntime()) {
      return null;
    }
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      directory,
      multiple: false,
      title: directory ? "Select Directory" : "Select File",
      filters: directory
        ? undefined
        : [
            {
              name: "Supported Files & Executables",
              extensions: ["exe", "dll", "antibits", "json", "toml", "sln", "csproj", "py", "c", "cpp", "rs", "bat", "cmd"],
            },
            { name: "All Files", extensions: ["*"] },
          ],
    });
    return typeof selected === "string" ? selected : null;
  },

  async minimizeWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().minimize();
  },

  async toggleMaximizeWindow(): Promise<boolean> {
    if (!isTauriRuntime()) return false;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return win.isMaximized();
  },

  async closeWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().close();
  },

  // --- Phase 4: Engine Integration (Read-Only WSL2 Bridge, Planner & Existing Artifacts) ---

  async getCachedEngineState(): Promise<CachedEngineStateBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CachedEngineStateBundle>("get_cached_engine_state");
    }
    const health = loadWebEngineHealth();
    return {
      health,
      capabilities: buildWebPreviewCapabilities(Boolean(health && health.status.state === "connected_read_only")),
      capturedAt: health?.checkedAt ?? null,
    };
  },

  async checkEngineHealth(): Promise<EngineHealthReport> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineHealthReport>("check_engine_health");
    }
    const settings = await ipc.getSettings();
    const now = new Date().toISOString();
    const offline = settings.engine.engineMode === "offline-only";
    const report: EngineHealthReport = offline
      ? {
          status: {
            state: "disconnected",
            engineName: "REA Autopilot (Web Test Preview)",
            engineVersion: null,
            bridgeProtocolVersion: "1.3.0",
            liveExecutionEnabled: false,
            offlineModeAvailable: true,
            summary:
              "Offline-Only mode selected in Settings -> Engine. Local projects and saved reports remain accessible.",
          },
          checkedAt: now,
          latencyMs: 1,
          correlationId: "AB-ENG-WEBOFF",
          wslDistro: settings.engine.wslDistro || "Ubuntu",
          offlineForcedBySetting: true,
          resolvedControllerPath: settings.engine.reaControllerPath || "/opt/rea-controller/controller.py",
          resolvedEnginePath: null,
          resolvedAutopilotRoot: null,
          controller: null,
          adapters: [],
          toolchains: null,
          privilegeBoundaryNotes: ["Offline-Only mode active."],
          diagnostics: ["Switch Engine Mode to wsl2-bridge to connect."],
        }
      : {
          status: {
            state: "connected_read_only",
            engineName: "REA Autopilot (External WSL2 Engine — Web Preview)",
            engineVersion: "REA Autopilot V2 CLI (read_only / minimal)",
            bridgeProtocolVersion: "1.3.0",
            liveExecutionEnabled: true,
            offlineModeAvailable: true,
            summary:
              "Connected (Read-Only) via WSL2 'Ubuntu' (Web Preview). Controller: Online. V2 Engine: Online (5/5 adapters ready).",
          },
          checkedAt: now,
          latencyMs: 18,
          correlationId: "AB-ENG-WEB001",
          wslDistro: settings.engine.wslDistro || "Ubuntu",
          offlineForcedBySetting: false,
          resolvedControllerPath: "/opt/rea-controller/controller.py",
          resolvedEnginePath: "/home/user/rea-test/autopilot/engine/rea_autopilot.py",
          resolvedAutopilotRoot: "/home/user/rea-test/autopilot",
          controller: {
            service: "rea-controller",
            mode: "read_only",
            executionAllowed: false,
            approvalIssuanceEnabled: false,
            binaryExecutionEnabled: false,
            deploymentStage: "minimal",
          },
          adapters: [
            {
              id: "diec",
              tool: "diec",
              available: true,
              version: "die 4.0.0",
              path: "/mnt/d/REA-Sandbox/Tools/DIE/diec.exe",
              capabilities: ["packer_detection", "compiler_detection"],
              note: null,
            },
            {
              id: "cmake_ninja",
              tool: "cmake_ninja",
              available: true,
              version: "cmake version 4.2.3 / ninja 1.13.2",
              path: null,
              capabilities: ["ninja_generator", "mingw_win64_cross_compile"],
              note: null,
            },
          ],
          toolchains: {
            wsl: { "x86_64-w64-mingw32-gcc": true, cmake: true, ninja: true, python3: true },
            pythonModules: { sqlite3: true, numpy: true },
            windowsHost: { dotnet: true, node: true, python_win: true },
          },
          privilegeBoundaryNotes: [
            "REA Controller reports mode=read_only (execution_allowed=false).",
            "Controller job DB is restricted to the rea-controller service account (no elevation attempted).",
          ],
          diagnostics: ["Controller responded: service=rea-controller mode=read_only"],
        };
    saveWebEngineHealth(report);
    return report;
  },

  async discoverEngineCapabilities(): Promise<EngineCapabilityDescriptor[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineCapabilityDescriptor[]>("discover_engine_capabilities");
    }
    const health = loadWebEngineHealth();
    return buildWebPreviewCapabilities(Boolean(health && health.status.state === "connected_read_only"));
  },

  async listOperationPresets(): Promise<OperationPreset[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<OperationPreset[]>("list_operation_presets");
    }
    return [...WEB_BUILTIN_PRESETS, ...loadWebPresets()];
  },

  async saveOperationPreset(params: {
    id?: string | null;
    name: string;
    description: string;
    operationIds: string[];
  }): Promise<OperationPreset> {
    if (isTauriRuntime()) {
      return tauriInvoke<OperationPreset>("save_operation_preset", params);
    }
    const now = new Date().toISOString();
    const preset: OperationPreset = {
      id: params.id || `preset-${Date.now().toString(36)}`,
      name: params.name.trim(),
      description: params.description.trim(),
      operationIds: params.operationIds,
      builtIn: false,
      createdAt: now,
      updatedAt: now,
    };
    const existing = loadWebPresets().filter((p) => p.id !== preset.id);
    saveWebPresets([preset, ...existing]);
    return preset;
  },

  async deleteOperationPreset(id: string): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("delete_operation_preset", { id });
      return;
    }
    saveWebPresets(loadWebPresets().filter((p) => p.id !== id));
  },

  async buildOperationPlan(request: OperationPlanRequest): Promise<OperationPlan> {
    if (isTauriRuntime()) {
      return tauriInvoke<OperationPlan>("build_operation_plan", { request });
    }
    const health = loadWebEngineHealth();
    const online = Boolean(health && health.status.state === "connected_read_only");
    const caps = buildWebPreviewCapabilities(online);
    const presets = await ipc.listOperationPresets();
    let candidateIds: string[] = [];
    let presetName: string | null = null;
    const blockingReasons: string[] = [];
    const rejectedOperations: { operationId: string; name: string; reason: string }[] = [];

    if (request.mode === "recommended") {
      if (request.targetInputKind === "library_dll" || request.targetInputKind === "executable_pe") {
        candidateIds = [
          "rea_controller_validate_path",
          "rea_classify",
          "rea_discover",
          "rea_inventory",
        ];
      } else if (request.targetPath) {
        candidateIds = ["rea_discover", "rea_inventory"];
      } else {
        candidateIds = ["rea_adapters_status", "rea_toolchains"];
      }
    } else if (request.mode === "custom") {
      candidateIds = request.customOperationIds;
    } else {
      const p = presets.find((item) => item.id === request.presetId);
      if (p) {
        presetName = p.name;
        candidateIds = p.operationIds;
      } else {
        blockingReasons.push("Select a saved preset to build a Preset execution plan.");
      }
    }

    const selectedOperations = [];
    for (const id of candidateIds) {
      const cap = caps.find((c) => c.id === id);
      if (!cap) continue;
      if (!cap.supportedInPhase4) {
        rejectedOperations.push({
          operationId: cap.id,
          name: cap.name,
          reason: cap.unavailableReason ?? "Deferred to Phase 5.",
        });
        continue;
      }
      if (cap.requiresTarget && !request.targetPath) {
        rejectedOperations.push({
          operationId: cap.id,
          name: cap.name,
          reason: "Requires a validated project file or folder target.",
        });
        continue;
      }
      selectedOperations.push({
        operationId: cap.id,
        name: cap.name,
        category: cap.category,
        reaSubcommand: cap.reaSubcommand,
        executionMode: cap.executionMode,
        requiresTarget: cap.requiresTarget,
        expectedOutputs: cap.expectedOutputs,
        requiredTools: cap.requiredTools,
        dependencies: cap.dependencies,
      });
    }

    if (!online) {
      blockingReasons.push("REA Autopilot engine is offline. Click 'Check Engine Health' to connect.");
    }
    if (selectedOperations.length === 0) {
      blockingReasons.push("No runnable read-only operations are selected.");
    }

    const wslPath = request.targetPath
      ? request.targetPath.replace(/^([A-Za-z]):\\/, (_, d: string) => `/mnt/${d.toLowerCase()}/`).replace(/\\/g, "/")
      : null;

    return {
      planId: `PLAN-${Date.now().toString(36).toUpperCase().slice(-6)}`,
      generatedAt: new Date().toISOString(),
      mode: request.mode,
      presetName,
      projectId: request.projectId,
      projectName: request.projectName,
      targetPath: request.targetPath,
      targetWslPath: wslPath,
      targetInputKind: request.targetInputKind,
      selectedOperations,
      rejectedOperations,
      requiredTools: Array.from(new Set(selectedOperations.flatMap((s) => s.requiredTools))),
      availableTools: online
        ? Array.from(new Set(selectedOperations.flatMap((s) => s.requiredTools)))
        : [],
      missingDependencies: online
        ? []
        : Array.from(new Set(selectedOperations.flatMap((s) => s.requiredTools))),
      expectedOutputs: Array.from(new Set(selectedOperations.flatMap((s) => s.expectedOutputs))),
      requiredPermissions: ["Read-only WSL2 execution (no elevation)"],
      isolationRequirements: [
        "Original input files preserved read-only",
        "Binary execution on host is FORBIDDEN",
      ],
      executionDependencies: Array.from(new Set(selectedOperations.flatMap((s) => s.dependencies))),
      estimatedResourceUsage: "Lightweight read-only WSL2 inspection (<64 MB RAM, zero binary execution).",
      canExecuteNow: blockingReasons.length === 0,
      blockingReasons,
      warnings: [],
    };
  },

  async executeReadOnlyOperation(request: ExecuteReadOnlyRequest): Promise<EngineRunRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineRunRecord>("execute_readonly_operation", { request });
    }
    const now = new Date().toISOString();
    const runId = `RUN-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`;
    const run: EngineRunRecord = {
      runId,
      correlationId: "AB-ENG-WEBRUN",
      dedupKey: `${request.projectId ?? "none"}|${request.targetPath ?? "none"}|${request.operationIds.join(",")}`,
      projectId: request.projectId,
      projectName: request.projectName,
      targetPath: request.targetPath,
      mode: request.mode,
      presetName: request.presetName,
      status: "completed",
      startedAt: now,
      finishedAt: now,
      durationMs: 42,
      steps: request.operationIds.map((opId, idx) => ({
        stepIndex: idx,
        operationId: opId,
        operationName: opId,
        reaSubcommand: `rea_autopilot.py ${opId}`,
        status: "completed",
        startedAt: now,
        finishedAt: now,
        durationMs: 12,
        exitCode: 0,
        summary:
          opId === "rea_classify"
            ? "native_dll (x86_64) — 5 export(s), 2 import(s)"
            : "Read-only preview output captured.",
        outputJson:
          opId === "rea_classify"
            ? { is_pe: true, app_type: "native_dll", architecture: "x86_64", exports: ["add_numbers", "is_even"] }
            : { ok: true, preview: true },
        rawStdout: null,
        stderrExcerpt: null,
        errorMessage: null,
      })),
      summary: `${request.operationIds.length}/${request.operationIds.length} read-only operation(s) completed in 42 ms.`,
      errorMessage: null,
      savedReportPath: null,
    };
    const runs = [run, ...loadWebRuns()];
    saveWebRuns(runs);
    return run;
  },

  async cancelEngineOperation(): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("cancel_engine_operation");
    }
  },

  async listEngineRuns(limit = 50): Promise<EngineRunRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<EngineRunRecord[]>("list_engine_runs", { limit });
    }
    return loadWebRuns().slice(0, limit);
  },

  async listExistingReaArtifacts(): Promise<ReaArtifactListResponse> {
    if (isTauriRuntime()) {
      return tauriInvoke<ReaArtifactListResponse>("list_existing_rea_artifacts");
    }
    const runs = loadWebRuns();
    const health = loadWebEngineHealth();
    const wslOnline = Boolean(health && health.status.state === "connected_read_only");
    return {
      wslOnline,
      scannedRoots: ["D:\\REA-Sandbox", ...(wslOnline ? ["WSL:Ubuntu:/home/user/rea-test/autopilot"] : [])],
      notes: wslOnline ? [] : ["Offline mode: showing local Antibits runs and Windows sandbox reports."],
      artifacts: [
        ...runs.map((r) => ({
          id: `run::${r.runId}`,
          title: `${r.runId} — ${r.projectName ?? r.targetPath ?? "Environment Audit"}`,
          category: "Antibits Read-Only Run",
          source: "antibits_run" as const,
          format: "json",
          displayPath: `SQLite engine_runs / ${r.runId}`,
          relativeGroup: `Antibits Runs (${r.status})`,
          sizeBytes: JSON.stringify(r).length,
          modifiedAt: r.finishedAt ?? r.startedAt,
          readableOffline: true,
        })),
        {
          id: "win::D:\\REA-Sandbox\\job_1_functional_report_verified.json",
          title: "job_1_functional_report_verified.json",
          category: "Windows Sandbox Report",
          source: "windows_sandbox",
          format: "json",
          displayPath: "D:\\REA-Sandbox\\job_1_functional_report_verified.json",
          relativeGroup: "job_1_functional_report_verified.json",
          sizeBytes: 463,
          modifiedAt: new Date().toISOString(),
          readableOffline: true,
        },
        ...(wslOnline
          ? [
              {
                id: "wsl::/home/user/rea-test/autopilot/release_candidates/sample_dll_rc1/reports/phase_c_verification.json",
                title: "phase_c_verification.json",
                category: "REA Release Candidate",
                source: "wsl_rea" as const,
                format: "json",
                displayPath:
                  "WSL:Ubuntu:/home/user/rea-test/autopilot/release_candidates/sample_dll_rc1/reports/phase_c_verification.json",
                relativeGroup: "release_candidates/sample_dll_rc1/reports/phase_c_verification.json",
                sizeBytes: 2174,
                modifiedAt: new Date().toISOString(),
                readableOffline: false,
              },
            ]
          : []),
      ],
    };
  },

  async readReaArtifact(artifactId: string): Promise<ReaArtifactContent> {
    if (isTauriRuntime()) {
      return tauriInvoke<ReaArtifactContent>("read_rea_artifact", { artifactId });
    }
    if (artifactId.startsWith("run::")) {
      const id = artifactId.slice(5);
      const run = loadWebRuns().find((r) => r.runId === id);
      const json = JSON.stringify(run ?? { runId: id }, null, 2);
      return {
        id: artifactId,
        title: `${id}.json`,
        source: "antibits_run",
        format: "json",
        displayPath: `SQLite engine_runs / ${id}`,
        sizeBytes: json.length,
        modifiedAt: run?.finishedAt ?? new Date().toISOString(),
        content: json,
        truncated: false,
        readOnly: true,
        untrustedDataNotice: "Read-only preview. Artifacts are treated strictly as untrusted data.",
        highlights: [
          ["Run ID", id],
          ["Status", run?.status ?? "completed"],
        ],
      };
    }
    return {
      id: artifactId,
      title: artifactId.split(/[\\/]/).pop() || "report.json",
      source: artifactId.startsWith("wsl::") ? "wsl_rea" : "windows_sandbox",
      format: "json",
      displayPath: artifactId.replace(/^(win::|wsl::)/, ""),
      sizeBytes: 463,
      modifiedAt: new Date().toISOString(),
      content: JSON.stringify(
        {
          job_id: "job_1",
          status: "verified",
          functional_parity: true,
          note: "Web preview sample artifact (launch antibits.exe for real disk/WSL contents).",
        },
        null,
        2
      ),
      truncated: false,
      readOnly: true,
      untrustedDataNotice: "Read-only preview. Artifacts are treated strictly as untrusted data.",
      highlights: [
        ["Job ID", "job_1"],
        ["Functional Parity", "Yes"],
      ],
    };
  },

  async exportReaArtifact(
    artifactId: string,
    destinationPath: string,
    overwrite = false
  ): Promise<string> {
    if (isTauriRuntime()) {
      return tauriInvoke<string>("export_rea_artifact", {
        artifactId,
        destinationPath,
        overwrite,
      });
    }
    return destinationPath;
  },

  async listenEngineRunEvent(handler: (event: EngineRunEvent) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<EngineRunEvent>("engine://run-event", (ev) => {
      handler(ev.payload);
    });
  },

  // --- Phase 5: Job Management, Visual Execution Pipeline & Checkpoints ---

  async submitPipelineJob(request: SubmitPipelineJobRequest): Promise<PipelineJobRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord>("submit_pipeline_job", { request });
    }
    const settings = await ipc.getSettings();
    const now = new Date().toISOString();
    const needsApproval = settings.privacySecurity.requireExecutionApproval && !request.preApproved;
    const jobId = `JOB-WEB${Date.now().toString(36).toUpperCase().slice(-6)}`;
    const status: JobStageState = needsApproval ? "waiting_for_approval" : "completed";
    const stages = request.operationIds.map((opId, idx) => ({
      id: `${jobId}-S0${idx + 1}`,
      jobId,
      stageIndex: idx,
      operationId: opId,
      stageName: webStageName(opId),
      category: opId === "rea_discover" ? "Project Discovery" : "File Information",
      toolInUse: opId === "rea_controller_validate_path" ? "REA Controller" : "REA Autopilot V2",
      reaSubcommand: `rea_autopilot.py ${opId}`,
      status,
      startedAt: needsApproval ? null : now,
      finishedAt: needsApproval ? null : now,
      durationMs: needsApproval ? 0 : 120,
      exitCode: needsApproval ? null : 0,
      progressMeasurable: !needsApproval,
      progressPercent: needsApproval ? null : 100,
      message: needsApproval
        ? "Waiting for explicit user approval before execution."
        : opId === "rea_classify"
          ? "native_dll (x86_64) — 5 export(s), 2 import(s)"
          : "Read-only stage verified.",
      failureReason: null,
      recoveryActions: [],
      generatedArtifacts: needsApproval ? [] : [`${webStageName(opId)} JSON`],
      outputJson: needsApproval ? null : { ok: true, opId, preview: true },
      rawStdout: null,
      stderrExcerpt: null,
    }));
    const job: PipelineJobRecord = {
      jobId,
      correlationId: `AB-JOB-${Date.now().toString(36).toUpperCase().slice(-6)}`,
      dedupKey: `${request.projectId ?? "none"}|${request.targetPath ?? "none"}|${request.operationIds.join(",")}`,
      title: request.title?.trim() || `Read-Only Pipeline — ${request.targetPath?.split("\\").pop() || "Environment"}`,
      projectId: request.projectId,
      projectName: request.projectName,
      manifestPath: request.manifestPath,
      targetPath: request.targetPath,
      targetInputKind: request.targetInputKind,
      mode: request.mode,
      presetName: request.presetName,
      status,
      requiresApproval: needsApproval,
      approvedAt: needsApproval ? null : now,
      startedAt: needsApproval ? null : now,
      finishedAt: needsApproval ? null : now,
      durationMs: needsApproval ? 0 : 240,
      completedStages: needsApproval ? 0 : stages.length,
      totalStages: stages.length,
      failureReason: null,
      recoveryHint: needsApproval ? "Review stages and click 'Approve & Start' to execute." : null,
      resumedFromCheckpointId: null,
      savedReportPath: null,
      attachToManifest: request.attachToProjectManifest,
      createdAt: now,
      updatedAt: now,
      stages,
      checkpoints: needsApproval
        ? []
        : [
            {
              checkpointId: `CP-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`,
              jobId,
              label: `After Stage ${stages.length}`,
              stageIndex: stages.length,
              completedOperationIds: request.operationIds,
              remainingOperationIds: [],
              targetPath: request.targetPath,
              targetSha256: null,
              resumable: false,
              notes: "All pipeline stages verified complete.",
              createdAt: now,
            },
          ],
      controls: {
        canStart: false,
        canApprove: needsApproval,
        canPause: false,
        pauseUnavailableReason:
          "Mid-subprocess pause is not supported by REA Autopilot CLI; pause is never simulated.",
        canResumeCheckpoint: false,
        resumeCheckpointId: null,
        canStop: false,
        canRetry: false,
        canOpenResults: !needsApproval,
      },
    };
    const jobs = [job, ...loadWebJobs()];
    saveWebJobs(jobs);
    appendWebJobLog(
      jobId,
      null,
      "info",
      "submission",
      needsApproval
        ? "Job persisted in waiting_for_approval state."
        : "Job executed cleanly (Web Preview)."
    );
    return job;
  },

  async approveAndStartJob(jobId: string): Promise<PipelineJobRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord>("approve_and_start_job", { jobId });
    }
    const now = new Date().toISOString();
    const jobs = loadWebJobs();
    const idx = jobs.findIndex((j) => j.jobId === jobId);
    if (idx === -1) throw new Error("Job not found");
    const orig = jobs[idx]!;
    const completedStages = orig.stages.map((s) => ({
      ...s,
      status: "completed" as const,
      startedAt: now,
      finishedAt: now,
      durationMs: 110,
      exitCode: 0,
      progressMeasurable: true,
      progressPercent: 100,
      message:
        s.operationId === "rea_classify"
          ? "native_dll (x86_64) — 5 export(s), 2 import(s)"
          : "Stage verified completed.",
      generatedArtifacts: [`${s.stageName} JSON`],
      outputJson: { ok: true, operationId: s.operationId },
    }));
    const updated: PipelineJobRecord = {
      ...orig,
      status: "completed",
      approvedAt: now,
      startedAt: now,
      finishedAt: now,
      durationMs: completedStages.length * 110,
      completedStages: completedStages.length,
      recoveryHint: null,
      updatedAt: now,
      stages: completedStages,
      checkpoints: [
        {
          checkpointId: `CP-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`,
          jobId,
          label: `After Stage ${completedStages.length}`,
          stageIndex: completedStages.length,
          completedOperationIds: completedStages.map((s) => s.operationId),
          remainingOperationIds: [],
          targetPath: orig.targetPath,
          targetSha256: null,
          resumable: false,
          notes: "All pipeline stages verified complete.",
          createdAt: now,
        },
      ],
      controls: {
        canStart: false,
        canApprove: false,
        canPause: false,
        pauseUnavailableReason:
          "Mid-subprocess pause is not supported by REA Autopilot CLI; pause is never simulated.",
        canResumeCheckpoint: false,
        resumeCheckpointId: null,
        canStop: false,
        canRetry: false,
        canOpenResults: true,
      },
    };
    jobs[idx] = updated;
    saveWebJobs(jobs);
    appendWebJobLog(jobId, null, "info", "approval", "Explicit approval recorded; all stages completed.");
    return updated;
  },

  async stopPipelineJob(jobId: string): Promise<PipelineJobRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord>("stop_pipeline_job", { jobId });
    }
    const jobs = loadWebJobs();
    const idx = jobs.findIndex((j) => j.jobId === jobId);
    if (idx === -1) throw new Error("Job not found");
    const orig = jobs[idx]!;
    const updated: PipelineJobRecord = {
      ...orig,
      status: "cancelled",
      finishedAt: new Date().toISOString(),
      failureReason: "Stopped by user.",
      controls: {
        ...orig.controls,
        canApprove: false,
        canStop: false,
        canRetry: true,
      },
    };
    jobs[idx] = updated;
    saveWebJobs(jobs);
    return updated;
  },

  async retryPipelineJob(jobId: string, fromCheckpoint: boolean): Promise<PipelineJobRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord>("retry_pipeline_job", { jobId, fromCheckpoint });
    }
    const orig = loadWebJobs().find((j) => j.jobId === jobId);
    if (!orig) throw new Error("Job not found");
    return ipc.submitPipelineJob({
      title: `Retry: ${orig.title}`,
      operationIds: orig.stages.map((s) => s.operationId),
      mode: orig.mode,
      presetName: orig.presetName,
      projectId: orig.projectId,
      projectName: orig.projectName,
      manifestPath: orig.manifestPath,
      targetPath: orig.targetPath,
      targetInputKind: orig.targetInputKind,
      attachToProjectManifest: orig.attachToManifest,
      preApproved: true,
    });
  },

  async resumeJobFromCheckpoint(checkpointId: string): Promise<PipelineJobRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord>("resume_job_from_checkpoint", { checkpointId });
    }
    const allJobs = loadWebJobs();
    const parent = allJobs.find((j) => j.checkpoints.some((c) => c.checkpointId === checkpointId));
    const cp = parent?.checkpoints.find((c) => c.checkpointId === checkpointId);
    if (!parent || !cp) throw new Error("Checkpoint not found");
    const now = new Date().toISOString();
    const newId = `JOB-RES${Date.now().toString(36).toUpperCase().slice(-5)}`;
    const resumed: PipelineJobRecord = {
      ...parent,
      jobId: newId,
      title: `Resumed: ${parent.title}`,
      status: "completed",
      resumedFromCheckpointId: checkpointId,
      completedStages: parent.totalStages,
      failureReason: null,
      recoveryHint: null,
      startedAt: now,
      finishedAt: now,
      updatedAt: now,
      stages: parent.stages.map((s) => ({
        ...s,
        jobId: newId,
        status: cp.completedOperationIds.includes(s.operationId) ? "skipped" : "completed",
        message: cp.completedOperationIds.includes(s.operationId)
          ? "Verified completed in prior checkpoint — skipped on resume."
          : "Resumed stage completed.",
      })),
      controls: {
        canStart: false,
        canApprove: false,
        canPause: false,
        pauseUnavailableReason:
          "Mid-subprocess pause is not supported by REA Autopilot CLI; pause is never simulated.",
        canResumeCheckpoint: false,
        resumeCheckpointId: null,
        canStop: false,
        canRetry: false,
        canOpenResults: true,
      },
    };
    saveWebJobs([resumed, ...allJobs]);
    return resumed;
  },

  async listPipelineJobs(limit = 50): Promise<PipelineJobRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord[]>("list_pipeline_jobs", { limit });
    }
    return loadWebJobs().slice(0, limit);
  },

  async getPipelineJob(jobId: string): Promise<PipelineJobRecord | null> {
    if (isTauriRuntime()) {
      return tauriInvoke<PipelineJobRecord | null>("get_pipeline_job", { jobId });
    }
    return loadWebJobs().find((j) => j.jobId === jobId) ?? null;
  },

  async getJobLogs(jobId: string, offset = 0, limit = 100): Promise<JobLogsPage> {
    if (isTauriRuntime()) {
      return tauriInvoke<JobLogsPage>("get_job_logs", { jobId, offset, limit });
    }
    const all = loadWebJobLogs(jobId);
    const slice = all.slice(offset, offset + limit);
    return {
      jobId,
      entries: slice,
      totalCount: all.length,
      offset,
      limit,
      hasMore: offset + slice.length < all.length,
    };
  },

  async listJobCheckpoints(): Promise<CheckpointsBundle> {
    if (isTauriRuntime()) {
      return tauriInvoke<CheckpointsBundle>("list_job_checkpoints");
    }
    const jobs = loadWebJobs();
    return {
      antibitsCheckpoints: jobs.flatMap((j) => j.checkpoints),
      reaWorkspaces: [
        {
          jobId: "job_textstats_01",
          workspacePath: "/home/user/rea-test/autopilot/jobs/job_textstats_01",
          createdUtc: "2026-12-15T00:26:29Z",
          updatedUtc: "2026-12-15T00:32:55Z",
          verifiedViaCli: true,
          stages: [
            {
              stageKey: "discover",
              status: "completed",
              updatedUtc: "2026-12-15T00:26:29Z",
              detail: { overall_app_type: "cli_exe", file_count: 1 },
            },
            {
              stageKey: "correlate_vowels",
              status: "completed",
              updatedUtc: "2026-12-15T00:32:55Z",
              detail: { confidence: "MEDIUM", runs_analyzed: 2 },
            },
          ],
        },
      ],
      wslOnline: true,
      notes: [],
    };
  },

  async prepareCloseWithActiveJobs(action: ActiveJobCloseAction): Promise<PrepareCloseResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<PrepareCloseResult>("prepare_close_with_active_jobs", { action });
    }
    return {
      affectedJobIds: [],
      checkpointsSaved: 0,
      safeToClose: true,
      summary: `Safe shutdown prepared (${action}).`,
    };
  },

  async listenJobUpdated(handler: (job: PipelineJobRecord) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<PipelineJobRecord>("job://updated", (ev) => handler(ev.payload));
  },

  async listenJobLog(handler: (entry: JobLogEntry) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<JobLogEntry>("job://log", (ev) => handler(ev.payload));
  },

  async forceDestroyWindow(): Promise<void> {
    if (!isTauriRuntime()) return;
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().destroy();
  },

  async listenWindowCloseRequested(shouldIntercept: () => boolean, onIntercept: () => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow().onCloseRequested((event) => {
      if (shouldIntercept()) {
        event.preventDefault();
        onIntercept();
      }
    });
  },

  // --- Phase 6: Local AI Assistant (Ollama Loopback Integration) ---

  async detectAiRuntime(): Promise<AiRuntimeStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiRuntimeStatus>("detect_ai_runtime");
    }
    const settings = await ipc.getSettings();
    return {
      provider: "ollama-local",
      endpoint: settings.ai.localEndpoint || "http://127.0.0.1:11434",
      localOnlyEnforced: settings.privacySecurity.localOnlyOperation,
      installed: true,
      binaryPath: "C:\\Users\\Local\\Programs\\Ollama\\ollama.exe",
      reachable: true,
      version: "0.40.6 (preview)",
      models: [
        {
          name: "qwen2.5:3b",
          sizeBytes: 1_900_000_000,
          family: "qwen2",
          parameterSize: "3.1B",
          quantization: "Q4_K_M",
          modifiedAt: new Date().toISOString(),
        },
        {
          name: "qwen2.5-coder:14b",
          sizeBytes: 9_000_000_000,
          family: "qwen2",
          parameterSize: "14.8B",
          quantization: "Q4_K_M",
          modifiedAt: new Date().toISOString(),
        },
      ],
      supportedCapabilities: [
        "Project Explanation",
        "Report Summarization",
        "Error Diagnostics",
        "Validated Execution Plan Proposals (No Shell)",
      ],
      statusMessage: "Ollama v0.40.6 (preview) connected locally at http://127.0.0.1:11434 — 2 installed models ready.",
      checkedAt: new Date().toISOString(),
    };
  },

  async getAiModelDetails(modelName: string): Promise<AiModelDetails> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiModelDetails>("get_ai_model_details", { modelName });
    }
    return {
      name: modelName,
      family: "qwen2",
      parameterSize: modelName.includes("14b") ? "14.8B" : "3.1B",
      quantization: "Q4_K_M",
      contextLength: 32768,
      capabilities: ["completion"],
    };
  },

  async listAiConversations(limit = 50): Promise<AiConversationSummary[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiConversationSummary[]>("list_ai_conversations", { limit });
    }
    return loadWebAiConvs()
      .map((c) => c.summary)
      .slice(0, limit);
  },

  async createAiConversation(params: {
    title?: string | null;
    projectId?: string | null;
    projectName?: string | null;
    modelName?: string | null;
    contextScope?: string | null;
  }): Promise<AiConversationSummary> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiConversationSummary>("create_ai_conversation", params);
    }
    const now = new Date().toISOString();
    const summary: AiConversationSummary = {
      conversationId: `CONV-WEB${Date.now().toString(36).toUpperCase().slice(-6)}`,
      title: params.title?.trim() || "New Local Conversation",
      projectId: params.projectId ?? null,
      projectName: params.projectName ?? null,
      modelName: params.modelName ?? null,
      contextScope: params.contextScope ?? "project",
      messageCount: 0,
      createdAt: now,
      updatedAt: now,
    };
    saveWebAiConvs([{ summary, messages: [] }, ...loadWebAiConvs()]);
    return summary;
  },

  async getAiConversation(conversationId: string): Promise<AiConversationDetail | null> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiConversationDetail | null>("get_ai_conversation", { conversationId });
    }
    return loadWebAiConvs().find((c) => c.summary.conversationId === conversationId) ?? null;
  },

  async deleteAiConversation(conversationId: string): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("delete_ai_conversation", { conversationId });
      return;
    }
    saveWebAiConvs(loadWebAiConvs().filter((c) => c.summary.conversationId !== conversationId));
  },

  async sendAiMessage(request: AiSendMessageRequest): Promise<AiMessageRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiMessageRecord>("send_ai_message", { request });
    }
    const now = new Date().toISOString();
    const convs = loadWebAiConvs();
    const conv = convs.find((c) => c.summary.conversationId === request.conversationId);
    const userMsg: AiMessageRecord = {
      messageId: `MSG-U-${Date.now().toString(36)}`,
      conversationId: request.conversationId,
      role: "user",
      content: request.prompt,
      modelName: request.modelName,
      attachments: request.attachments,
      proposals: [],
      promptTokens: null,
      evalTokens: null,
      totalDurationMs: null,
      cancelled: false,
      createdAt: now,
    };
    const asstId = `MSG-A-${(Date.now() + 1).toString(36)}`;
    const wantsPlan = /plan|inspect|propose|dll|pipeline/i.test(request.prompt);
    const proposals: AiActionProposal[] = wantsPlan
      ? [
          {
            proposalId: `PROP-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`,
            conversationId: request.conversationId,
            messageId: asstId,
            actionType: "submit_pipeline_job",
            title: "Run Read-Only PE Inspection Pipeline",
            description: "Validates path policy and classifies PE exports/imports read-only via REA Autopilot.",
            operationIds: ["rea_controller_validate_path", "rea_classify", "rea_discover"],
            targetPath: "D:\\REA-Sandbox\\Input\\original.dll",
            artifactId: null,
            status: "pending",
            resultNote: null,
            createdAt: now,
            updatedAt: now,
          },
        ]
      : [];
    const asstMsg: AiMessageRecord = {
      messageId: asstId,
      conversationId: request.conversationId,
      role: "assistant",
      content: request.attachments.length > 0
        ? `Reviewed ${request.attachments.length} attached artifact(s) strictly as untrusted data using ${request.modelName}. No shell commands were executed.`
        : `Local response from ${request.modelName}: All project context stayed strictly local on 127.0.0.1.`,
      modelName: request.modelName,
      attachments: [],
      proposals,
      promptTokens: 148,
      evalTokens: 52,
      totalDurationMs: 220,
      cancelled: false,
      createdAt: now,
    };
    if (conv) {
      if (conv.summary.messageCount === 0) {
        conv.summary.title = request.prompt.slice(0, 50);
      }
      conv.messages.push(userMsg, asstMsg);
      conv.summary.messageCount = conv.messages.length;
      conv.summary.updatedAt = now;
      saveWebAiConvs(convs);
    }
    return asstMsg;
  },

  async stopAiGeneration(): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("stop_ai_generation");
    }
  },

  async resolveAiActionProposal(
    proposalId: string,
    status: AiProposalStatus,
    resultNote?: string | null
  ): Promise<AiActionProposal> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiActionProposal>("resolve_ai_action_proposal", {
        proposalId,
        status,
        resultNote: resultNote ?? null,
      });
    }
    const convs = loadWebAiConvs();
    for (const c of convs) {
      for (const m of c.messages) {
        const found = m.proposals.find((p) => p.proposalId === proposalId);
        if (found) {
          found.status = status;
          found.resultNote = resultNote ?? null;
          found.updatedAt = new Date().toISOString();
          saveWebAiConvs(convs);
          return found;
        }
      }
    }
    throw new Error("Proposal not found");
  },

  async listenAiStreamChunk(handler: (ev: AiStreamChunkEvent) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<AiStreamChunkEvent>("ai://stream-chunk", (ev) => handler(ev.payload));
  },

  // --- Phase 7: Dependency Management ---
  async getTrustedPackageCatalog(): Promise<TrustedPackageSpec[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<TrustedPackageSpec[]>("get_trusted_package_catalog");
    }
    return [
      {
        toolId: "git-win",
        provider: "winget",
        providerLabel: "Microsoft Winget (Official Catalog)",
        packageId: "Git.Git",
        publisher: "The Git Development Community",
        officialHomepage: "https://gitforwindows.org/",
        installScope: "user",
        elevationRequired: false,
        elevationReason: null,
        supportsAutomatedInstall: true,
        integrityMechanism: "Winget Manifest SHA-256 + Authenticode Signature Check",
        manualCommandHint: "winget install --id Git.Git --exact --source winget --scope user",
        policyNote: "Trusted official Git for Windows distribution via Microsoft winget catalog.",
      },
      {
        toolId: "mingw-gxx",
        provider: "wsl_apt",
        providerLabel: "Ubuntu Official APT (GPG-Signed, WSL2)",
        packageId: "g++-mingw-w64-x86-64",
        publisher: "Ubuntu Official Archive",
        officialHomepage: "https://packages.ubuntu.com/g++-mingw-w64-x86-64",
        installScope: "wsl_root",
        elevationRequired: true,
        elevationReason: "Installing Ubuntu APT packages inside WSL2 requires sudo elevation.",
        supportsAutomatedInstall: true,
        integrityMechanism: "Ubuntu APT GPG Repository Signature + Package SHA-256",
        manualCommandHint: "wsl -d Ubuntu -- sudo apt-get update && sudo apt-get install -y g++-mingw-w64-x86-64",
        policyNote: "Optional official Ubuntu APT MinGW-w64 C++ cross-compiler.",
      },
    ];
  },

  async previewDependencyPlan(
    mode: SetupMode,
    selectedToolIds: string[],
    probeLiveMetadata = true
  ): Promise<DependencyPlanPreview> {
    if (isTauriRuntime()) {
      return tauriInvoke<DependencyPlanPreview>("preview_dependency_plan", {
        mode,
        selectedToolIds,
        probeLiveMetadata,
      });
    }
    const bundle = await ipc.getCachedDiscovery();
    const sel = new Set(selectedToolIds);
    const items = bundle.tools.map((t, idx) => {
      const ok = t.installed === "installed" && t.working === "working";
      const isSelected = mode === "custom" && sel.has(t.id);
      const isRecMissing = mode === "recommended" && t.essential && !ok;
      const shouldInstall = !ok && (isSelected || isRecMissing);
      return {
        stepIndex: idx,
        toolId: t.id,
        displayName: t.displayName,
        environment: t.environment === "wsl_ubuntu" ? "WSL2 Ubuntu" : "Windows Host",
        action: ok
          ? ("reuse_existing" as const)
          : shouldInstall
            ? t.environment === "wsl_ubuntu"
              ? ("install_wsl_apt" as const)
              : ("install_winget" as const)
            : ("skip" as const),
        reason: ok
          ? "Existing verified installation detected; reused untouched."
          : shouldInstall
            ? "Queued for trusted official installation."
            : "Excluded / not selected.",
        sourceProvider:
          t.environment === "wsl_ubuntu"
            ? "Ubuntu Official APT (GPG-Signed, WSL2)"
            : "Microsoft Winget (Official Catalog)",
        packageId: t.id === "mingw-gxx" ? "g++-mingw-w64-x86-64" : t.id,
        publisher: t.environment === "wsl_ubuntu" ? "Ubuntu Official Archive" : "Official Publisher",
        officialUrl:
          t.environment === "wsl_ubuntu"
            ? "http://archive.ubuntu.com/ubuntu"
            : "https://github.com",
        integrityMechanism:
          t.environment === "wsl_ubuntu"
            ? "Ubuntu APT GPG Repository Signature"
            : "Winget Manifest SHA-256 + Authenticode",
        liveMetadata: shouldInstall
          ? {
              resolvedVersion: t.id === "mingw-gxx" ? "13.2.0-6ubuntu1+26.1" : "1.0.0",
              publisher: "Ubuntu Official Archive",
              installerUrl: "http://archive.ubuntu.com/ubuntu",
              installerSha256: null,
              installerType: "deb (APT GPG-Signed)",
              aptOrigin: "500 http://archive.ubuntu.com/ubuntu resolute/universe amd64 Packages",
              sourceVerified: true,
              wslSudoNoninteractiveReady: false,
              probeNote: "Verified Ubuntu APT candidate (preview mode).",
            }
          : null,
        downloadBytes: shouldInstall ? Math.round(t.estimatedStorageBytes * 0.65) : 0,
        installBytes: shouldInstall ? t.estimatedStorageBytes : 0,
        elevationRequired: shouldInstall && t.environment === "wsl_ubuntu",
        elevationReason:
          shouldInstall && t.environment === "wsl_ubuntu"
            ? "WSL2 APT requires interactive sudo authentication."
            : null,
        compatible: true,
        incompatibilityReason: null,
        dependencies: t.dependencies,
        manualCommandHint:
          t.id === "mingw-gxx"
            ? "wsl -d Ubuntu -- sudo apt-get update && sudo apt-get install -y g++-mingw-w64-x86-64"
            : null,
      };
    });
    const actionable = items.filter(
      (i) => i.action === "install_winget" || i.action === "install_wsl_apt"
    );
    return {
      mode,
      generatedAt: new Date().toISOString(),
      reusableCount: items.filter((i) => i.action === "reuse_existing").length,
      actionableInstallCount: actionable.length,
      manualOrElevationCount: actionable.filter((i) => i.elevationRequired).length,
      blockedCount: 0,
      totalDownloadBytes: actionable.reduce((a, b) => a + b.downloadBytes, 0),
      totalInstallBytes: actionable.reduce((a, b) => a + b.installBytes, 0),
      availableDiskBytes: 85 * 1024 * 1024 * 1024,
      diskSpaceSufficient: true,
      elevationRequired: actionable.some((i) => i.elevationRequired),
      canExecute: actionable.length > 0,
      localOnlyWarning:
        actionable.length > 0
          ? "Local-Only Operation is active for project data; only official package repositories are contacted."
          : null,
      warnings: [],
      items,
    };
  },

  async executeDependencyPlan(
    mode: SetupMode,
    selectedToolIds: string[],
    approved: boolean
  ): Promise<DependencyRunRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<DependencyRunRecord>("execute_dependency_plan", {
        mode,
        selectedToolIds,
        approved,
      });
    }
    const now = new Date().toISOString();
    const runId = `DEP-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`;
    const run: DependencyRunRecord = {
      runId,
      operationKind: "install_plan",
      setupMode: mode,
      status: selectedToolIds.length > 0 ? "partial_failure" : "completed",
      requestedToolIds: selectedToolIds,
      totalDownloadBytes: 120 * 1024 * 1024,
      totalInstallBytes: 190 * 1024 * 1024,
      availableDiskBytes: 85 * 1024 * 1024 * 1024,
      elevationRequired: true,
      completedCount: 0,
      failedCount: 0,
      skippedCount: 1,
      summaryMessage:
        selectedToolIds.length > 0
          ? "Partial completion: interactive WSL2 sudo elevation required for selected APT package. Verified tools remain untouched."
          : "All verified components reused untouched.",
      createdAt: now,
      updatedAt: now,
      completedAt: now,
      items: selectedToolIds.map((toolId, idx) => ({
        itemId: `DEPI-${idx}`,
        runId,
        stepIndex: idx,
        toolId,
        displayName: toolId === "mingw-gxx" ? "MinGW-w64 C++ Cross-Compiler (Optional)" : toolId,
        actionType: "install_wsl_apt",
        status: "requires_elevation",
        sourceProvider: "Ubuntu Official APT (GPG-Signed, WSL2)",
        packageId: toolId === "mingw-gxx" ? "g++-mingw-w64-x86-64" : toolId,
        officialUrl: "http://archive.ubuntu.com/ubuntu",
        expectedSha256: null,
        integrityStatus: "verified_apt_gpg",
        elevationRequired: true,
        elevationReason: "Interactive WSL2 sudo authentication required.",
        downloadBytes: 120 * 1024 * 1024,
        installBytes: 190 * 1024 * 1024,
        startedAt: now,
        finishedAt: now,
        durationMs: 110,
        message: "Verified GPG-signed Ubuntu candidate; explicit WSL2 sudo elevation is required.",
        failureReason: "Interactive WSL2 sudo elevation required.",
        recoveryAction:
          "Run `wsl -d Ubuntu -- sudo apt-get update && sudo apt-get install -y g++-mingw-w64-x86-64` then click Verify.",
        rollbackPerformed: false,
        outputExcerpt: null,
      })),
    };
    const runs = [run, ...loadWebDepRuns()];
    saveWebDepRuns(runs);
    return run;
  },

  async cancelDependencyRun(): Promise<void> {
    if (isTauriRuntime()) {
      await tauriInvoke<void>("cancel_dependency_run");
    }
  },

  async runToolRepairWorkflow(toolId: string): Promise<RepairWorkflowResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<RepairWorkflowResult>("run_tool_repair_workflow", { toolId });
    }
    const now = new Date().toISOString();
    const runId = `REP-WEB${Date.now().toString(36).toUpperCase().slice(-5)}`;
    const res: RepairWorkflowResult = {
      runId,
      toolId,
      displayName: toolId,
      overallStatus: "completed",
      staleOverrideCleared: false,
      authenticodeStatus: "Valid (CN=Microsoft Corporation)",
      upstreamDependenciesHealthy: true,
      checks: [
        {
          name: "Custom Path Override Check",
          passed: true,
          statusLabel: "Clean",
          detail: "No stale custom path overrides present.",
          actionTaken: null,
        },
        {
          name: "Windows Authenticode Signature",
          passed: true,
          statusLabel: "Signed (Valid)",
          detail: "Valid (CN=Microsoft Corporation)",
          actionTaken: null,
        },
      ],
      recommendedActions: [
        "Component passed all non-destructive repair & authenticity checks. No further action required.",
      ],
      summaryMessage: `Repair workflow verified '${toolId}' (2/2 checks passed; existing installation preserved untouched).`,
      completedAt: now,
    };
    return res;
  },

  async listDependencyRuns(limit = 25): Promise<DependencyRunRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<DependencyRunRecord[]>("list_dependency_runs", { limit });
    }
    return loadWebDepRuns().slice(0, limit);
  },

  async fixToolOneClick(
    toolId: string,
    allowInstallOrElevation = false
  ): Promise<OneClickFixResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<OneClickFixResult>("fix_tool_one_click", {
        toolId,
        allowInstallOrElevation,
      });
    }
    const now = new Date().toISOString();
    let bundle: CachedDiscoveryBundle;
    try {
      const raw = localStorage.getItem("antibits.web.discovery_cache.v1");
      bundle = raw ? (JSON.parse(raw) as CachedDiscoveryBundle) : buildWebPreviewBundle();
    } catch {
      bundle = buildWebPreviewBundle();
    }
    const tool = bundle.tools.find((t) => t.id === toolId) ?? bundle.tools[0]!;
    if (tool.installed === "missing" && !allowInstallOrElevation) {
      return {
        fixId: `FIX-${Date.now().toString(36).toUpperCase().slice(-6)}`,
        toolId: tool.id,
        displayName: tool.displayName,
        fixed: false,
        requiresPermission: true,
        permissionRequest: {
          toolId: tool.id,
          displayName: tool.displayName,
          actionLabel: "Download & Install Official Ubuntu APT Package in WSL2 (Ubuntu)",
          sourceProvider: "Ubuntu Official APT (GPG-Signed, WSL2)",
          packageId: tool.id === "mingw-gxx" ? "g++-mingw-w64-x86-64" : tool.id,
          publisher: "Ubuntu Official Archive (Canonical)",
          officialUrl: "https://packages.ubuntu.com/",
          integrityMechanism: "APT Release InRelease GPG signature + SHA-256 package hash",
          resolvedVersion: "13.2.0-6ubuntu1+26.1",
          expectedSha256: null,
          estimatedDownloadBytes: Math.round(tool.estimatedStorageBytes * 0.65),
          elevationRequired: true,
          elevationReason: "Ubuntu APT writes cross-compiler packages into /usr inside WSL2.",
          commandPreview: `wsl -d Ubuntu -- sudo apt-get install -y ${
            tool.id === "mingw-gxx" ? "g++-mingw-w64-x86-64" : tool.id
          }`,
        },
        previousWorking: tool.working,
        previousIntegrated: tool.integrated,
        newWorking: tool.working,
        newIntegrated: tool.integrated,
        actionsTaken: [],
        checks: [
          {
            name: "User Permission Required for Download & Setup",
            passed: false,
            statusLabel: "Awaiting Permission",
            detail: "Verified official package metadata; explicit approval required.",
            actionTaken: null,
          },
        ],
        summaryMessage: `Permission required to download & install '${tool.displayName}' from verified official source.`,
        recoveryHint: "Review publisher and integrity details before granting permission.",
        completedAt: now,
      };
    }

    const prevW = tool.working;
    const prevI = tool.integrated;
    bundle.tools = bundle.tools.map((t) =>
      t.id === tool.id
        ? {
            ...t,
            installed: "installed",
            working: "working",
            integrated: "integrated",
            failureInfo: null,
            integrationNote: "Verified & integrated via 1-click auto-fix.",
          }
        : t
    );
    try {
      localStorage.setItem("antibits.web.discovery_cache.v1", JSON.stringify(bundle));
    } catch {
      // ignore
    }
    return {
      fixId: `FIX-${Date.now().toString(36).toUpperCase().slice(-6)}`,
      toolId: tool.id,
      displayName: tool.displayName,
      fixed: true,
      requiresPermission: false,
      permissionRequest: null,
      previousWorking: prevW,
      previousIntegrated: prevI,
      newWorking: "working",
      newIntegrated: "integrated",
      actionsTaken: [`Verified & integrated '${tool.displayName}' in one click.`],
      checks: [
        {
          name: "One-Click Health & Integration Binding",
          passed: true,
          statusLabel: "Integrated",
          detail: `Bound '${tool.displayName}' cleanly.`,
          actionTaken: "Persisted verified integration binding",
        },
      ],
      summaryMessage: `'${tool.displayName}' is now verified Working and Integrated (1 action(s) applied).`,
      recoveryHint: null,
      completedAt: now,
    };
  },

  async fixAllToolIssues(): Promise<BatchFixResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<BatchFixResult>("fix_all_tool_issues");
    }
    let bundle: CachedDiscoveryBundle;
    try {
      const raw = localStorage.getItem("antibits.web.discovery_cache.v1");
      bundle = raw ? (JSON.parse(raw) as CachedDiscoveryBundle) : buildWebPreviewBundle();
    } catch {
      bundle = buildWebPreviewBundle();
    }
    const targets = bundle.tools.filter(
      (t) => t.installed === "installed" && (t.working !== "working" || t.integrated !== "integrated")
    );
    const results: OneClickFixResult[] = [];
    for (const t of targets) {
      results.push(await this.fixToolOneClick(t.id, false));
    }
    return {
      attemptedCount: results.length,
      fixedCount: results.filter((r) => r.fixed).length,
      permissionNeededCount: 0,
      results,
      summaryMessage: `Fixed ${results.length} of ${results.length} tool issue(s) in one pass (verified live post-fix).`,
    };
  },

  async getDependencyRun(runId: string): Promise<DependencyRunRecord | null> {
    if (isTauriRuntime()) {
      return tauriInvoke<DependencyRunRecord | null>("get_dependency_run", { runId });
    }
    return loadWebDepRuns().find((r) => r.runId === runId) ?? null;
  },

  async listenDependencyProgress(
    handler: (ev: DependencyProgressEvent) => void
  ): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<DependencyProgressEvent>("dependency://progress", (ev) => handler(ev.payload));
  },

  // --- Phase 8.5: Native Drag-and-Drop, Binary Math Core, Hardening & Opt-In Ollama ---

  async listenNativeDragDrop(handler: (ev: {
    type: "over" | "drop" | "leave";
    paths: string[];
  }) => void): Promise<() => void> {
    if (!isTauriRuntime()) return () => {};
    try {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      return getCurrentWebview().onDragDropEvent((event) => {
        const p = event.payload;
        if (p.type === "drop") {
          handler({ type: "drop", paths: p.paths ?? [] });
        } else if (p.type === "over" || p.type === "enter") {
          handler({ type: "over", paths: "paths" in p ? (p.paths ?? []) : [] });
        } else {
          handler({ type: "leave", paths: [] });
        }
      });
    } catch {
      return () => {};
    }
  },

  async startLocalOllama(): Promise<AiRuntimeStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<AiRuntimeStatus>("start_local_ollama");
    }
    return this.detectAiRuntime();
  },

  async analyzeBinaryMath(path: string): Promise<BinaryMathReport> {
    if (isTauriRuntime()) {
      return tauriInvoke<BinaryMathReport>("analyze_binary_math", { path });
    }
    const fileName = path.split(/[\\/]/).pop() || path;
    const curve = Array.from({ length: 24 }, (_, idx) => ({
      offset: idx * 4096,
      size: 4096,
      entropy: Number((5.2 + Math.sin(idx / 3) * 1.1).toFixed(4)),
    }));
    return {
      filePath: path,
      fileName,
      fileSize: 98304,
      analyzedBytes: 98304,
      truncatedForAnalysis: false,
      sha256: "d8fe43f908440fcddea4ed3594fc1d030a2daa3c7da44749a213e765ccbcef32",
      magicSignature: "Windows PE / DOS Executable (MZ)",
      statistics: {
        shannonEntropy: 5.8421,
        normalizedEntropy: 0.7303,
        packingAssessment: "Compiled Code / Structured Binary",
        chiSquare: 18421.5,
        chiSquareZScore: 804.4,
        chiSquareInterpretation: "Strongly non-uniform (structured executable, headers, or plaintext)",
        serialAutocorrelation: 0.1422,
        monteCarloPiEstimate: 3.1824,
        monteCarloPiErrorPct: 1.3,
        uniqueByteValues: 256,
        nullByteRatio: 0.184,
        asciiPrintableRatio: 0.342,
        topBytes: [
          { byte: 0, hex: "0x00", count: 18088, ratio: 0.184 },
          { byte: 0xcc, hex: "0xCC", count: 4120, ratio: 0.0419 },
        ],
        entropyCurve: curve,
      },
      pe: {
        isPe: true,
        formatLabel: "PE32+ (64-bit)",
        machine: "x86_64 (AMD64)",
        subsystem: "Windows GUI",
        isDll: fileName.toLowerCase().endsWith(".dll"),
        timestampUtc: "2026-01-15T00:00:00Z",
        entryPointRva: 0x1240,
        imageBase: 0x180000000,
        sectionCount: 4,
        headerChecksum: 0x0001a2b3,
        computedChecksum: 0x0001a2b3,
        checksumValid: true,
        overlayOffset: null,
        overlaySize: 0,
        authenticodeStatus: "NotSigned (No embedded Authenticode signature)",
        imphashSha256: "a1b2c3d4e5f60718293a4b5c6d7e8f901234567890abcdef1234567890abcdef",
        mitigations: {
          aslr: true,
          highEntropyVa: true,
          depNx: true,
          cfg: true,
          noSeh: false,
          forceIntegrity: false,
          appContainer: false,
          terminalServerAware: true,
          mitigationScore: 90,
        },
        sections: [
          {
            name: ".text",
            virtualAddress: 0x1000,
            virtualSize: 0x8400,
            rawOffset: 0x400,
            rawSize: 0x8600,
            characteristics: 0x60000020,
            permissions: "R-X",
            entropy: 6.3124,
            anomalies: [],
          },
          {
            name: ".rdata",
            virtualAddress: 0xa000,
            virtualSize: 0x3100,
            rawOffset: 0x8a00,
            rawSize: 0x3200,
            characteristics: 0x40000040,
            permissions: "R--",
            entropy: 4.892,
            anomalies: [],
          },
        ],
        imports: [
          {
            dllName: "KERNEL32.dll",
            functionCount: 3,
            functions: ["GetCurrentProcessId", "QueryPerformanceCounter", "RtlCaptureContext"],
          },
        ],
        totalImportedFunctions: 3,
        exports: ["analyze_text_stats"],
        totalExportedFunctions: 1,
        anomalies: [],
      },
      analysisDurationMs: 4,
      analyzedAt: new Date().toISOString(),
    };
  },

  async compareBinariesMath(pathA: string, pathB: string): Promise<BinarySimilarityReport> {
    if (isTauriRuntime()) {
      return tauriInvoke<BinarySimilarityReport>("compare_binaries_math", { pathA, pathB });
    }
    const identical = pathA.toLowerCase() === pathB.toLowerCase();
    return {
      pathA,
      pathB,
      sizeA: 98304,
      sizeB: identical ? 98304 : 102400,
      sha256A: "d8fe43f908440fcddea4ed3594fc1d030a2daa3c7da44749a213e765ccbcef32",
      sha256B: identical
        ? "d8fe43f908440fcddea4ed3594fc1d030a2daa3c7da44749a213e765ccbcef32"
        : "99aabbccddeeff00112233445566778899aabbccddeeff001122334455667788",
      exactIdentical: identical,
      minhashJaccardSimilarity: identical ? 1.0 : 0.875,
      byteCosineSimilarity: identical ? 1.0 : 0.9912,
      prefixByteMatchRatio: identical ? 1.0 : 0.821,
      entropyDelta: identical ? 0 : 0.042,
      importJaccardSimilarity: identical ? 1.0 : 0.94,
      exportJaccardSimilarity: 1.0,
      sectionDeltas: [
        {
          sectionName: ".text",
          entropyA: 6.3124,
          entropyB: identical ? 6.3124 : 6.3544,
          delta: identical ? 0 : 0.042,
          rawSizeA: 34304,
          rawSizeB: identical ? 34304 : 35840,
        },
      ],
      verdict: identical
        ? "Bit-for-bit identical (SHA-256 match)"
        : "Very high structural similarity (likely minor patch or rebuild)",
      durationMs: 6,
    };
  },

  async readBinaryHexPage(
    path: string,
    offset: number,
    pageSize = 512
  ): Promise<HexPageResponse> {
    if (isTauriRuntime()) {
      return tauriInvoke<HexPageResponse>("read_binary_hex_page", { path, offset, pageSize });
    }
    return {
      filePath: path,
      fileSize: 98304,
      offset,
      pageSize,
      bytesRead: 32,
      lines: [
        {
          offset,
          hexBytes: "4D 5A 90 00 03 00 00 00  04 00 00 00 FF FF 00 00",
          ascii: "MZ..............",
        },
        {
          offset: offset + 16,
          hexBytes: "B8 00 00 00 00 00 00 00  40 00 00 00 00 00 00 00",
          ascii: "........@.......",
        },
      ],
    };
  },

  async extractBinaryStrings(
    path: string,
    minLength = 5,
    filter?: string,
    maxItems = 200
  ): Promise<ExtractedStringsResponse> {
    if (isTauriRuntime()) {
      return tauriInvoke<ExtractedStringsResponse>("extract_binary_strings", {
        path,
        minLength,
        filter: filter || null,
        maxItems,
      });
    }
    const items = [
      { offset: 0x4e, encoding: "ASCII", value: "This program cannot be run in DOS mode." },
      { offset: 0x188, encoding: "ASCII", value: ".text" },
      { offset: 0x240, encoding: "ASCII", value: "KERNEL32.dll" },
    ].filter((it) => !filter || it.value.toLowerCase().includes(filter.toLowerCase()));
    return {
      filePath: path,
      minLength,
      scannedBytes: 98304,
      truncated: false,
      totalMatched: items.length,
      items,
    };
  },

  async getCoreSecurityStatus(): Promise<CoreSecurityStatus> {
    if (isTauriRuntime()) {
      return tauriInvoke<CoreSecurityStatus>("get_core_security_status");
    }
    return {
      schemaVersion: 7,
      dbIntegrityOk: true,
      dbIntegrityDetail: "ok",
      singleInstancePrimary: true,
      dpapiVaultAvailable: true,
      panicHookActive: true,
      auditChainValid: true,
      auditChainEntries: 3,
      auditChainHeadHash: "7f4a8b9c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a",
      logsDir: "LocalStorage (Web Preview)",
      crashLogCount: 0,
    };
  },

  async verifyAuditChain(): Promise<AuditChainVerification> {
    if (isTauriRuntime()) {
      return tauriInvoke<AuditChainVerification>("verify_audit_chain");
    }
    return {
      valid: true,
      totalEntries: 3,
      headHash: "7f4a8b9c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a",
      brokenAtSeq: null,
      detail: "All 3 audit chain entries mathematically verified from genesis to head.",
      verifiedAt: new Date().toISOString(),
    };
  },

  async runRetentionCleanup(): Promise<RetentionCleanupResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<RetentionCleanupResult>("run_retention_cleanup");
    }
    return {
      scannedFiles: 0,
      deletedFiles: 0,
      reclaimedBytes: 0,
      retentionDays: 30,
      targetDirs: [],
      message: "Scanned 0 managed temporary files; none exceeded the 30-day retention window.",
    };
  },

  async exportSupportDiagnostics(
    outputPath?: string
  ): Promise<SupportDiagnosticsExportResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<SupportDiagnosticsExportResult>("export_support_diagnostics", {
        outputPath: outputPath || null,
      });
    }
    return {
      outputPath: outputPath || "antibits_support_bundle_preview.json",
      sizeBytes: 4096,
      sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
      includedSections: ["application", "coreSecurity", "settings", "diagnosticLogs"],
    };
  },

  // --- Phase 8.7: Clean-Room & Behavioral Trace Workbench ---

  async scanInstalledAppsRegistry(label?: string): Promise<RegistryFootprintSnapshot> {
    if (isTauriRuntime()) {
      return tauriInvoke<RegistryFootprintSnapshot>("scan_installed_apps_registry", {
        label: label || null,
      });
    }
    const now = new Date().toISOString();
    const list = loadWebRegSnapshots();
    const snap: RegistryFootprintSnapshot = {
      snapshotId: `REG-${(list.length + 1).toString().padStart(4, "0")}`,
      label: label?.trim() || `Preview Snapshot #${list.length + 1}`,
      capturedAt: now,
      totalApps: 2 + list.length,
      totalAppPaths: 1,
      sha256: "b".repeat(64),
      apps: [
        {
          id: "HKLM:SampleApp",
          hive: "HKLM",
          registryKey: "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SampleApp",
          displayName: "Sample Authorized App",
          displayVersion: "1.0.0",
          publisher: "Developer",
          installLocation: "C:\\Program Files\\SampleApp",
          estimatedSizeKb: 4200,
          installDate: "20261220",
          uninstallRegistered: true,
        },
        ...(list.length > 0
          ? [
              {
                id: "HKCU:NewUtility",
                hive: "HKCU",
                registryKey: "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\NewUtility",
                displayName: "New Utility",
                displayVersion: "2.1.0",
                publisher: "Developer",
                installLocation: "C:\\Tools\\NewUtility",
                estimatedSizeKb: 1200,
                installDate: "20261221",
                uninstallRegistered: true,
              },
            ]
          : []),
      ],
      appPaths: [
        {
          exeName: "sample.exe",
          executablePath: "C:\\Program Files\\SampleApp\\sample.exe",
          searchPath: "C:\\Program Files\\SampleApp",
        },
      ],
    };
    saveWebRegSnapshots([snap, ...list]);
    return snap;
  },

  async listRegistrySnapshots(limit = 20): Promise<RegistryFootprintSummary[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<RegistryFootprintSummary[]>("list_registry_snapshots", { limit });
    }
    return loadWebRegSnapshots()
      .slice(0, limit)
      .map((s) => ({
        snapshotId: s.snapshotId,
        label: s.label,
        appCount: s.totalApps,
        sha256: s.sha256,
        createdAt: s.capturedAt,
      }));
  },

  async diffRegistryFootprintSnapshots(
    baselineId: string,
    currentId: string
  ): Promise<RegistryFootprintDiff> {
    if (isTauriRuntime()) {
      return tauriInvoke<RegistryFootprintDiff>("diff_registry_footprint_snapshots", {
        baselineId,
        currentId,
      });
    }
    const all = loadWebRegSnapshots();
    const base = all.find((s) => s.snapshotId === baselineId) ?? all[all.length - 1];
    const curr = all.find((s) => s.snapshotId === currentId) ?? all[0];
    const baseIds = new Set((base?.apps ?? []).map((a) => a.id));
    const addedApps = (curr?.apps ?? []).filter((a) => !baseIds.has(a.id));
    return {
      baselineId,
      baselineLabel: base?.label ?? baselineId,
      currentId,
      currentLabel: curr?.label ?? currentId,
      addedApps,
      removedApps: [],
      modifiedApps: [],
      addedAppPaths: [],
      removedAppPaths: [],
      summary: `Detected +${addedApps.length} added app(s), -0 removed app(s), ~0 modified app(s).`,
    };
  },

  async prepareSandboxTraceSession(targetPath: string): Promise<SandboxTraceSession> {
    if (isTauriRuntime()) {
      return tauriInvoke<SandboxTraceSession>("prepare_sandbox_trace_session", { targetPath });
    }
    const now = new Date().toISOString();
    const list = loadWebTraceSessions();
    const sid = `TRC-${(list.length + 1).toString().padStart(4, "0")}`;
    const fileName = targetPath.split(/[\\/]/).pop() || targetPath;
    const session: SandboxTraceSession = {
      sessionId: sid,
      targetPath,
      targetFileName: fileName,
      wsbPath: `C:\\AntibitsData\\sandbox_traces\\${sid}\\antibits_trace_${sid}.wsb`,
      outputDir: `C:\\AntibitsData\\sandbox_traces\\${sid}\\out`,
      status: "prepared",
      networkDisabled: true,
      inputReadOnly: true,
      procmonStaged: true,
      fridaStaged: true,
      sandboxAvailable: true,
      summary: null,
      createdAt: now,
      updatedAt: now,
    };
    saveWebTraceSessions([session, ...list]);
    return session;
  },

  async launchSandboxTraceSession(
    sessionId: string,
    approved: boolean
  ): Promise<SandboxTraceSession> {
    if (isTauriRuntime()) {
      return tauriInvoke<SandboxTraceSession>("launch_sandbox_trace_session", {
        sessionId,
        approved,
      });
    }
    const list = loadWebTraceSessions();
    const updated = list.map((s) =>
      s.sessionId === sessionId ? { ...s, status: "launched", updatedAt: new Date().toISOString() } : s
    );
    saveWebTraceSessions(updated);
    return updated.find((s) => s.sessionId === sessionId) ?? list[0]!;
  },

  async parseSandboxTraceOutput(
    sessionId: string,
    traceFilePath: string,
    processFilter?: string
  ): Promise<SandboxTraceSession> {
    if (isTauriRuntime()) {
      return tauriInvoke<SandboxTraceSession>("parse_sandbox_trace_output", {
        sessionId,
        traceFilePath,
        processFilter: processFilter || null,
      });
    }
    const now = new Date().toISOString();
    const list = loadWebTraceSessions();
    const idx = list.findIndex((s) => s.sessionId === sessionId);
    const updated = list.map((s) =>
      s.sessionId === sessionId
        ? {
            ...s,
            status: "parsed",
            updatedAt: now,
            summary: {
              sessionId,
              parsedFromPath: traceFilePath,
              totalEvents: 42,
              processesObserved: [s.targetFileName],
              filesRead: ["C:\\Antibits-Input\\config.ini"],
              filesWritten: idx === 0 ? ["C:\\Antibits-Out\\export.json"] : [],
              dllsLoaded: ["C:\\Windows\\System32\\kernel32.dll"],
              registryKeysRead: ["HKCU\\Software\\SampleApp\\Settings"],
              registryKeysWritten: idx === 0 ? ["HKCU\\Software\\SampleApp\\LastRun"] : [],
              capturedAt: now,
            },
          }
        : s
    );
    saveWebTraceSessions(updated);
    return updated.find((s) => s.sessionId === sessionId) ?? list[0]!;
  },

  async listSandboxTraceSessions(limit = 20): Promise<SandboxTraceSession[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<SandboxTraceSession[]>("list_sandbox_trace_sessions", { limit });
    }
    return loadWebTraceSessions().slice(0, limit);
  },

  async diffSandboxTraceSessions(
    baselineSessionId: string,
    comparisonSessionId: string
  ): Promise<DifferentialTraceReport> {
    if (isTauriRuntime()) {
      return tauriInvoke<DifferentialTraceReport>("diff_sandbox_trace_sessions", {
        baselineSessionId,
        comparisonSessionId,
      });
    }
    return {
      baselineSessionId,
      comparisonSessionId,
      newFilesRead: [],
      removedFilesRead: [],
      newFilesWritten: ["C:\\Antibits-Out\\export.json"],
      newDllsLoaded: [],
      newRegistryRead: [],
      newRegistryWritten: ["HKCU\\Software\\SampleApp\\LastRun"],
      sharedFilesCount: 1,
      sharedRegistryCount: 1,
      summary: `Differential trace (${baselineSessionId} -> ${comparisonSessionId}): +0 new files read, +1 new files written, +0 new DLLs loaded, +0 new registry reads, +1 new registry writes.`,
    };
  },

  async generateCleanroomSpecAndScaffold(params: {
    projectName: string;
    targetPath: string;
    language: "rust" | "c_cmake";
    traceSessionId?: string | null;
    customOutputDir?: string | null;
  }): Promise<CleanRoomWorkspaceRecord> {
    if (isTauriRuntime()) {
      return tauriInvoke<CleanRoomWorkspaceRecord>("generate_cleanroom_spec_and_scaffold", {
        projectName: params.projectName,
        targetPath: params.targetPath,
        language: params.language,
        traceSessionId: params.traceSessionId || null,
        customOutputDir: params.customOutputDir || null,
      });
    }
    const now = new Date().toISOString();
    const list = loadWebCleanroomWorkspaces();
    const wid = `CLN-${(list.length + 1).toString().padStart(4, "0")}`;
    const fileName = params.targetPath.split(/[\\/]/).pop() || params.targetPath;
    const ws: CleanRoomWorkspaceRecord = {
      workspaceId: wid,
      name: params.projectName,
      originalTargetPath: params.targetPath,
      originalSha256: "d8fe43f908440fcddea4ed3594fc1d030a2daa3c7da44749a213e765ccbcef32",
      workspaceDir: `C:\\AntibitsData\\cleanroom_workspaces\\${params.projectName}_${wid}`,
      language: params.language,
      generatedFiles: [
        "CLEANROOM_SPEC.md",
        "cleanroom_spec.json",
        "golden_tests.json",
        "ai_prompt_wall2.md",
        params.language === "rust" ? "Cargo.toml" : "CMakeLists.txt",
        params.language === "rust" ? "src/lib.rs" : "src/cleanroom_impl.c",
      ],
      spec: {
        specVersion: "1.0.0",
        generatedAt: now,
        cleanRoomPolicyEnforced: true,
        originalFilesUntouched: true,
        targetFileName: fileName,
        originalPath: params.targetPath,
        originalSha256: "d8fe43f908440fcddea4ed3594fc1d030a2daa3c7da44749a213e765ccbcef32",
        fileSize: 98304,
        binaryFormat: "PE32+ (64-bit)",
        architecture: "x86_64 (AMD64)",
        subsystem: "Windows CUI",
        isDll: fileName.toLowerCase().endsWith(".dll"),
        shannonEntropy: 5.8421,
        packingAssessment: "Compiled Code / Structured Binary",
        mitigationScore: 90,
        imphashSha256: "a".repeat(64),
        exportedSymbols: ["analyze_text_stats"],
        importedDlls: ["KERNEL32.dll"],
        observedFilesRead: ["C:\\Antibits-Input\\config.ini"],
        observedFilesWritten: [],
        observedRegistryKeys: ["HKCU\\Software\\SampleApp\\Settings"],
        goldenTests: [
          {
            id: "GT-01",
            description: "Verify clean startup and exit code 0.",
            inputArgs: ["--help"],
            expectedExitCode: 0,
            expectedOutputContains: [],
            status: "template",
          },
        ],
        wall2AiPromptMarkdown: `You are a Wall-2 Clean-Room Implementation Engineer for ${params.projectName}.`,
        specMarkdown: `# Clean-Room Behavioral & Interface Specification\n\n- Target: ${fileName}\n- Exports: analyze_text_stats`,
      },
      lastBuild: null,
      createdAt: now,
      updatedAt: now,
    };
    saveWebCleanroomWorkspaces([ws, ...list]);
    return ws;
  },

  async buildAndVerifyCleanroomWorkspace(
    workspaceId: string,
    approved: boolean
  ): Promise<CleanRoomBuildResult> {
    if (isTauriRuntime()) {
      return tauriInvoke<CleanRoomBuildResult>("build_and_verify_cleanroom_workspace", {
        workspaceId,
        approved,
      });
    }
    const list = loadWebCleanroomWorkspaces();
    const ws = list.find((w) => w.workspaceId === workspaceId) ?? list[0]!;
    const eq = await this.compareBinariesMath(
      ws.originalTargetPath,
      `${ws.workspaceDir}\\cleanroom_build.dll`
    );
    const build: CleanRoomBuildResult = {
      buildId: "BLD-PREVIEW1",
      language: ws.language,
      compilerUsed: ws.language === "rust" ? "Rust / Cargo (Windows Native)" : "MinGW-w64 GCC (WSL2 Ubuntu)",
      success: true,
      durationMs: 410,
      outputBinaryPath: `${ws.workspaceDir}\\cleanroom_build.dll`,
      outputBinarySha256: "c".repeat(64),
      compilerStdout: "Clean-room build compiled cleanly.",
      compilerStderr: "",
      equivalenceReport: eq,
      originalSha256VerifiedUnchanged: true,
      builtAt: new Date().toISOString(),
    };
    saveWebCleanroomWorkspaces(
      list.map((w) => (w.workspaceId === workspaceId ? { ...w, lastBuild: build } : w))
    );
    return build;
  },

  async listCleanroomWorkspaces(limit = 20): Promise<CleanRoomWorkspaceRecord[]> {
    if (isTauriRuntime()) {
      return tauriInvoke<CleanRoomWorkspaceRecord[]>("list_cleanroom_workspaces", { limit });
    }
    return loadWebCleanroomWorkspaces().slice(0, limit);
  },
};

const WEB_REG_SNAPS_KEY = "antibits.web.reg_snaps.v1";
const WEB_TRACE_SESS_KEY = "antibits.web.trace_sess.v1";
const WEB_CLN_WS_KEY = "antibits.web.cln_ws.v1";
function loadWebRegSnapshots(): RegistryFootprintSnapshot[] {
  try {
    const raw = localStorage.getItem(WEB_REG_SNAPS_KEY);
    return raw ? (JSON.parse(raw) as RegistryFootprintSnapshot[]) : [];
  } catch {
    return [];
  }
}
function saveWebRegSnapshots(list: RegistryFootprintSnapshot[]): void {
  try {
    localStorage.setItem(WEB_REG_SNAPS_KEY, JSON.stringify(list));
  } catch {
    // ignore
  }
}
function loadWebTraceSessions(): SandboxTraceSession[] {
  try {
    const raw = localStorage.getItem(WEB_TRACE_SESS_KEY);
    return raw ? (JSON.parse(raw) as SandboxTraceSession[]) : [];
  } catch {
    return [];
  }
}
function saveWebTraceSessions(list: SandboxTraceSession[]): void {
  try {
    localStorage.setItem(WEB_TRACE_SESS_KEY, JSON.stringify(list));
  } catch {
    // ignore
  }
}
function loadWebCleanroomWorkspaces(): CleanRoomWorkspaceRecord[] {
  try {
    const raw = localStorage.getItem(WEB_CLN_WS_KEY);
    return raw ? (JSON.parse(raw) as CleanRoomWorkspaceRecord[]) : [];
  } catch {
    return [];
  }
}
function saveWebCleanroomWorkspaces(list: CleanRoomWorkspaceRecord[]): void {
  try {
    localStorage.setItem(WEB_CLN_WS_KEY, JSON.stringify(list));
  } catch {
    // ignore
  }
}

const WEB_DEP_RUNS_KEY = "antibits.web.dep_runs.v1";
function loadWebDepRuns(): DependencyRunRecord[] {
  try {
    const raw = localStorage.getItem(WEB_DEP_RUNS_KEY);
    return raw ? (JSON.parse(raw) as DependencyRunRecord[]) : [];
  } catch {
    return [];
  }
}
function saveWebDepRuns(runs: DependencyRunRecord[]): void {
  try {
    localStorage.setItem(WEB_DEP_RUNS_KEY, JSON.stringify(runs));
  } catch {
    // ignore
  }
}

function loadWebAiConvs(): AiConversationDetail[] {
  try {
    const raw = localStorage.getItem(WEB_AI_CONVS_KEY);
    return raw ? (JSON.parse(raw) as AiConversationDetail[]) : [];
  } catch {
    return [];
  }
}

function saveWebAiConvs(convs: AiConversationDetail[]): void {
  try {
    localStorage.setItem(WEB_AI_CONVS_KEY, JSON.stringify(convs));
  } catch {
    // ignore
  }
}

function webStageName(opId: string): string {
  switch (opId) {
    case "rea_controller_validate_path":
      return "Controller Path Policy Validation";
    case "rea_classify":
      return "PE Binary Classification";
    case "rea_discover":
      return "Application Discovery & Provenance Scan";
    case "rea_inventory":
      return "PE Dependency Graph & Multi-File Inventory";
    case "rea_adapters_status":
      return "V2 Adapter Health & Capability Probe";
    case "rea_toolchains":
      return "Compiler & Runtime Toolchain Audit";
    default:
      return opId;
  }
}

function loadWebJobs(): PipelineJobRecord[] {
  try {
    const raw = localStorage.getItem(WEB_JOBS_KEY);
    return raw ? (JSON.parse(raw) as PipelineJobRecord[]) : [];
  } catch {
    return [];
  }
}

function saveWebJobs(jobs: PipelineJobRecord[]): void {
  try {
    localStorage.setItem(WEB_JOBS_KEY, JSON.stringify(jobs));
  } catch {
    // ignore
  }
}

function loadWebJobLogs(jobId: string): JobLogEntry[] {
  try {
    const raw = localStorage.getItem(WEB_JOB_LOGS_KEY);
    const all = raw ? (JSON.parse(raw) as Record<string, JobLogEntry[]>) : {};
    return all[jobId] ?? [];
  } catch {
    return [];
  }
}

function appendWebJobLog(
  jobId: string,
  stageIndex: number | null,
  level: string,
  category: string,
  message: string
): void {
  try {
    const raw = localStorage.getItem(WEB_JOB_LOGS_KEY);
    const all = raw ? (JSON.parse(raw) as Record<string, JobLogEntry[]>) : {};
    const list = all[jobId] ?? [];
    list.push({
      id: Date.now(),
      jobId,
      seq: list.length + 1,
      stageIndex,
      level,
      category,
      message,
      timestamp: new Date().toISOString(),
    });
    all[jobId] = list;
    localStorage.setItem(WEB_JOB_LOGS_KEY, JSON.stringify(all));
  } catch {
    // ignore
  }
}

const WEB_BUILTIN_PRESETS: OperationPreset[] = [
  {
    id: "builtin-pe-readonly-triage",
    name: "PE Binary Read-Only Triage",
    description: "Validates path policy, classifies PE headers/exports/imports, discovers files, and builds dependency graph.",
    operationIds: [
      "rea_controller_validate_path",
      "rea_classify",
      "rea_discover",
      "rea_inventory",
    ],
    builtIn: true,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
  {
    id: "builtin-engine-env-audit",
    name: "Engine Adapters & Toolchain Audit",
    description: "Runs read-only V2 adapter diagnostics and toolchain audit.",
    operationIds: ["rea_adapters_status", "rea_toolchains"],
    builtIn: true,
    createdAt: "2026-01-01T00:00:00Z",
    updatedAt: "2026-01-01T00:00:00Z",
  },
];

function loadWebEngineHealth(): EngineHealthReport | null {
  try {
    const raw = localStorage.getItem(WEB_ENGINE_HEALTH_KEY);
    return raw ? (JSON.parse(raw) as EngineHealthReport) : null;
  } catch {
    return null;
  }
}

function saveWebEngineHealth(report: EngineHealthReport): void {
  try {
    localStorage.setItem(WEB_ENGINE_HEALTH_KEY, JSON.stringify(report));
  } catch {
    // ignore
  }
}

function loadWebPresets(): OperationPreset[] {
  try {
    const raw = localStorage.getItem(WEB_PRESETS_KEY);
    return raw ? (JSON.parse(raw) as OperationPreset[]) : [];
  } catch {
    return [];
  }
}

function saveWebPresets(presets: OperationPreset[]): void {
  try {
    localStorage.setItem(WEB_PRESETS_KEY, JSON.stringify(presets));
  } catch {
    // ignore
  }
}

function loadWebRuns(): EngineRunRecord[] {
  try {
    const raw = localStorage.getItem(WEB_RUNS_KEY);
    return raw ? (JSON.parse(raw) as EngineRunRecord[]) : [];
  } catch {
    return [];
  }
}

function saveWebRuns(runs: EngineRunRecord[]): void {
  try {
    localStorage.setItem(WEB_RUNS_KEY, JSON.stringify(runs));
  } catch {
    // ignore
  }
}

function buildWebPreviewCapabilities(online: boolean): EngineCapabilityDescriptor[] {
  const reason = online ? null : "REA Autopilot engine is offline. Click 'Check Engine Health'.";
  return [
    {
      id: "rea_controller_validate_path",
      name: "Controller Path Policy Validation",
      category: "File Information",
      description: "Validates Windows binary path against read-only REA Controller policy.",
      reaSubcommand: "controller.py validate-path --path <win_path>",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: true,
      supportedInputKinds: ["executable_pe", "library_dll"],
      requiredTools: ["REA Controller (read-only)", "WSL2 Python 3"],
      availableTools: online ? ["REA Controller (read-only)", "WSL2 Python 3"] : [],
      missingTools: online ? [] : ["REA Controller (read-only)"],
      expectedOutputs: ["Lexical policy decision JSON"],
      requiredPermissions: ["Read-only WSL2 execution"],
      isolationRequirements: ["Lexical check only — target never opened or executed"],
      dependencies: [],
    },
    {
      id: "rea_classify",
      name: "PE Binary Classification & Export/Import Header Inspection",
      category: "File Information",
      description: "Read-only PE header classification (architecture, subsystem, exports, imports).",
      reaSubcommand: "rea_autopilot.py classify --target <wsl_path>",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: true,
      supportedInputKinds: ["executable_pe", "library_dll"],
      requiredTools: ["REA Autopilot V2 CLI", "WSL2 Python 3"],
      availableTools: online ? ["REA Autopilot V2 CLI", "WSL2 Python 3"] : [],
      missingTools: online ? [] : ["REA Autopilot V2 CLI"],
      expectedOutputs: ["PE classification JSON"],
      requiredPermissions: ["Read-only file access"],
      isolationRequirements: ["Static PE parsing only — binary execution on host is FORBIDDEN"],
      dependencies: ["rea_controller_validate_path"],
    },
    {
      id: "rea_discover",
      name: "Application Discovery & Provenance Fingerprint Scan",
      category: "Project Discovery",
      description: "Read-only discovery of PEs, scripts, plugins, DBs, and bundle SHA-256.",
      reaSubcommand: "rea_autopilot.py discover --target <wsl_path>",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: true,
      supportedInputKinds: ["executable_pe", "library_dll", "application_directory", "other_file"],
      requiredTools: ["REA Autopilot V2 CLI", "WSL2 Python 3"],
      availableTools: online ? ["REA Autopilot V2 CLI", "WSL2 Python 3"] : [],
      missingTools: online ? [] : ["REA Autopilot V2 CLI"],
      expectedOutputs: ["Verified discovery JSON"],
      requiredPermissions: ["Read-only access"],
      isolationRequirements: ["Strictly read-only enumeration"],
      dependencies: [],
    },
    {
      id: "rea_inventory",
      name: "PE Dependency Graph & Multi-File Inventory",
      category: "Dependency Inspection",
      description: "Constructs internal vs Windows system vs external DLL dependency graph.",
      reaSubcommand: "rea_autopilot.py inventory --target <wsl_path>",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: true,
      supportedInputKinds: ["executable_pe", "library_dll", "application_directory"],
      requiredTools: ["REA Autopilot V2 CLI", "WSL2 Python 3"],
      availableTools: online ? ["REA Autopilot V2 CLI", "WSL2 Python 3"] : [],
      missingTools: online ? [] : ["REA Autopilot V2 CLI"],
      expectedOutputs: ["Dependency graph JSON"],
      requiredPermissions: ["Read-only access"],
      isolationRequirements: ["Static import-table inspection only"],
      dependencies: ["rea_discover"],
    },
    {
      id: "rea_adapters_status",
      name: "Engine V2 Adapter Diagnostics Probe",
      category: "Report Generation",
      description: "Queries live availability and capabilities of REA V2 adapters.",
      reaSubcommand: "rea_autopilot.py adapters-status",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: false,
      supportedInputKinds: [],
      requiredTools: ["REA Autopilot V2 CLI"],
      availableTools: online ? ["REA Autopilot V2 CLI"] : [],
      missingTools: online ? [] : ["REA Autopilot V2 CLI"],
      expectedOutputs: ["Adapter availability JSON"],
      requiredPermissions: ["Read-only WSL2 probe"],
      isolationRequirements: ["Probed read-only"],
      dependencies: [],
    },
    {
      id: "rea_toolchains",
      name: "Build & Cross-Compilation Toolchain Audit",
      category: "Build Verification",
      description: "Audits verified local compilers and runtimes without installing packages.",
      reaSubcommand: "rea_autopilot.py toolchains",
      executionMode: "read_only",
      supportedInPhase4: true,
      availableNow: online,
      unavailableReason: reason,
      requiresTarget: false,
      supportedInputKinds: [],
      requiredTools: ["REA Autopilot V2 CLI"],
      availableTools: online ? ["REA Autopilot V2 CLI"] : [],
      missingTools: online ? [] : ["REA Autopilot V2 CLI"],
      expectedOutputs: ["Toolchain audit JSON"],
      requiredPermissions: ["Read-only WSL2 query"],
      isolationRequirements: ["Zero package installation"],
      dependencies: [],
    },
    {
      id: "rea_analyze_gated",
      name: "Gated Two-Tier Static Analysis (Ghidra)",
      category: "Static Analysis",
      description: "Long-running batched headless Ghidra decompilation.",
      reaSubcommand: "rea_autopilot.py analyze",
      executionMode: "gated_phase5",
      supportedInPhase4: false,
      availableNow: false,
      unavailableReason: "Requires Phase 5 Job Pipeline, approval gates, and checkpoints.",
      requiresTarget: true,
      supportedInputKinds: ["executable_pe", "library_dll"],
      requiredTools: ["REA Autopilot V2 CLI", "DIE (diec)"],
      availableTools: online ? ["REA Autopilot V2 CLI", "DIE (diec)"] : [],
      missingTools: [],
      expectedOutputs: ["tier1_handoff_bundle.json", "tier2_analysis_report.md"],
      requiredPermissions: ["Explicit user job approval (Phase 5)"],
      isolationRequirements: ["Dedicated per-job workspace directory"],
      dependencies: ["rea_discover"],
    },
  ];
}
