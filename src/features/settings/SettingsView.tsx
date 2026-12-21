import { useEffect, useState } from "react";
import { Download, RotateCcw, Save, ShieldCheck, Trash2 } from "lucide-react";
import { useSettingsStore } from "@/stores/settingsStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useEngineStore } from "@/stores/engineStore";
import { useAiStore } from "@/stores/aiStore";
import { ipc, normalizeAppError } from "@/services/ipc";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { StatusPill } from "@/components/common/StatusPill";
import { AntibitsLogo, GitHubMarkIcon } from "@/components/common/AntibitsLogo";
import type { SettingsCategory } from "@/types/workspace";
import type {
  AuditChainVerification,
  CoreSecurityStatus,
  RetentionCleanupResult,
  SupportDiagnosticsExportResult,
} from "@/types/analysis";

const CATEGORIES: { id: SettingsCategory; label: string }[] = [
  { id: "general", label: "General" },
  { id: "appearance", label: "Appearance" },
  { id: "engine", label: "Engine" },
  { id: "ai", label: "AI" },
  { id: "tools", label: "Tools" },
  { id: "workspace", label: "Workspace" },
  { id: "performance", label: "Performance" },
  { id: "privacy", label: "Privacy & Security" },
  { id: "about", label: "About" },
];

const ACCENT_PRESETS = [
  { name: "Violet (Default)", hex: "#8B5CF6" },
  { name: "Cobalt", hex: "#3B82F6" },
  { name: "Emerald", hex: "#10B981" },
  { name: "Amber", hex: "#F59E0B" },
  { name: "Rose", hex: "#EC4899" },
];

export function SettingsView() {
  const activeCategory = useWorkspaceStore((s) => s.activeSettingsCategory);
  const setActiveCategory = useWorkspaceStore((s) => s.setActiveSettingsCategory);
  const setTabDirty = useWorkspaceStore((s) => s.setTabDirty);
  const resetLayout = useWorkspaceStore((s) => s.resetLayout);
  const metadata = useWorkspaceStore((s) => s.metadata);
  const engineStatus = useWorkspaceStore((s) => s.engineStatus);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const engineHealth = useEngineStore((s) => s.health);
  const checkingEngine = useEngineStore((s) => s.checkingHealth);
  const checkEngineHealth = useEngineStore((s) => s.checkHealth);
  const aiRuntime = useAiStore((s) => s.runtime);
  const detectingAi = useAiStore((s) => s.detectingRuntime);
  const detectAiRuntime = useAiStore((s) => s.detectRuntime);
  const startLocalOllama = useAiStore((s) => s.startLocalOllama);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [securityStatus, setSecurityStatus] = useState<CoreSecurityStatus | null>(null);
  const [auditResult, setAuditResult] = useState<AuditChainVerification | null>(null);
  const [verifyingAudit, setVerifyingAudit] = useState(false);
  const [cleanupResult, setCleanupResult] = useState<RetentionCleanupResult | null>(null);
  const [runningCleanup, setRunningCleanup] = useState(false);
  const [diagExport, setDiagExport] = useState<SupportDiagnosticsExportResult | null>(null);
  const [exportingDiag, setExportingDiag] = useState(false);

  useEffect(() => {
    if (activeCategory === "privacy" || activeCategory === "about") {
      void ipc.getCoreSecurityStatus().then(setSecurityStatus).catch(() => {});
    }
  }, [activeCategory]);

  const draft = useSettingsStore((s) => s.draft);
  const dirty = useSettingsStore((s) => s.dirty);
  const saving = useSettingsStore((s) => s.saving);
  const error = useSettingsStore((s) => s.error);
  const updateDraft = useSettingsStore((s) => s.updateDraft);
  const saveDraft = useSettingsStore((s) => s.saveDraft);
  const discardDraft = useSettingsStore((s) => s.discardDraft);
  const resetToDefaults = useSettingsStore((s) => s.resetToDefaults);
  const clearError = useSettingsStore((s) => s.clearError);

  useEffect(() => {
    setTabDirty("settings", dirty);
  }, [dirty, setTabDirty]);

  const handleSave = async () => {
    const ok = await saveDraft();
    if (ok) {
      pushNotification({
        level: "success",
        title: "Settings Saved",
        message: "Validated configuration persisted to local SQLite storage.",
      });
    }
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Sticky Header Bar */}
      <div className="px-6 py-3 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-2.5">
          <h1 className="text-section font-semibold text-fg-primary">Settings</h1>
          {dirty ? (
            <StatusPill variant="warning">Unsaved Changes</StatusPill>
          ) : (
            <StatusPill variant="success">Synced</StatusPill>
          )}
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void resetToDefaults()}
            disabled={saving}
            className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-primary text-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Reset Defaults
          </button>
          {dirty && (
            <button
              type="button"
              onClick={discardDraft}
              className="px-2.5 py-1 border border-border-subtle bg-panel-primary text-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover"
            >
              Discard
            </button>
          )}
          <button
            type="button"
            onClick={() => void handleSave()}
            disabled={!dirty || saving}
            className="inline-flex items-center gap-1.5 px-3 py-1 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40 transition-opacity duration-fast"
          >
            <Save className="h-3.5 w-3.5" />
            {saving ? "Saving..." : "Save Settings"}
          </button>
        </div>
      </div>

      {/* Category Pills + Content */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="max-w-4xl mx-auto space-y-5">
          <div className="flex flex-wrap gap-1 border-b border-border-subtle pb-3" role="tablist">
            {CATEGORIES.map((c) => (
              <button
                key={c.id}
                type="button"
                role="tab"
                aria-selected={activeCategory === c.id}
                onClick={() => setActiveCategory(c.id)}
                className={`px-2.5 py-1 text-secondary border transition-colors duration-fast ${
                  activeCategory === c.id
                    ? "border-accent bg-accent-muted text-fg-primary"
                    : "border-border-subtle bg-panel-secondary text-fg-muted hover:text-fg-secondary"
                }`}
              >
                {c.label}
              </button>
            ))}
          </div>

          {error && <ErrorBanner error={error} onDismiss={clearError} />}

          {activeCategory === "general" && (
            <div className="space-y-4">
              <SettingRow label="Startup Behavior" description="Choose what opens when Antibits launches.">
                <select
                  aria-label="Startup Behavior"
                  value={draft.general.startupBehavior}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.general.startupBehavior = e.target.value as typeof s.general.startupBehavior;
                      return s;
                    })
                  }
                  className="h-8 px-2.5 bg-app border border-border-subtle text-secondary text-fg-primary"
                >
                  <option value="welcome">Show Welcome Workspace</option>
                  <option value="restore-last">Restore Previous Layout & Tabs</option>
                  <option value="blank">Empty Workspace</option>
                </select>
              </SettingRow>

              <SettingRow label="Maximum Recent Projects" description="Number of recent project entries retained locally.">
                <input
                  type="number"
                  min={1}
                  max={50}
                  aria-label="Maximum Recent Projects"
                  value={draft.general.maxRecentProjects}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.general.maxRecentProjects = Number(e.target.value) || 10;
                      return s;
                    })
                  }
                  className="h-8 w-24 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>

              <SettingRow label="Default Workspace Directory" description="Optional base directory for new Antibits projects (no hardcoded machine paths).">
                <input
                  type="text"
                  aria-label="Default Workspace Directory"
                  value={draft.general.defaultWorkspaceDir}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.general.defaultWorkspaceDir = e.target.value;
                      return s;
                    })
                  }
                  placeholder="Configured on project creation"
                  className="h-8 w-72 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>

              <SettingRow label="Interface Language" description="Display locale for interface text.">
                <select
                  aria-label="Interface Language"
                  value={draft.general.language}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.general.language = e.target.value;
                      return s;
                    })
                  }
                  className="h-8 px-2.5 bg-app border border-border-subtle text-secondary text-fg-primary"
                >
                  <option value="en-US">English (United States)</option>
                </select>
              </SettingRow>
            </div>
          )}

          {activeCategory === "appearance" && (
            <div className="space-y-4">
              <SettingRow label="Theme" description="OLED-inspired high-contrast dark developer workspace.">
                <StatusPill variant="neutral">OLED Dark (#09090B)</StatusPill>
              </SettingRow>

              <SettingRow label="Accent Color" description="Centralized --accent token; immediately updates highlights and focus states.">
                <div className="flex flex-wrap items-center gap-2">
                  {ACCENT_PRESETS.map((preset) => (
                    <button
                      key={preset.hex}
                      type="button"
                      title={preset.name}
                      aria-label={`Accent ${preset.name}`}
                      onClick={() =>
                        updateDraft((s) => {
                          s.appearance.accentColor = preset.hex;
                          return s;
                        })
                      }
                      className={`h-6 w-6 border transition-transform duration-fast ${
                        draft.appearance.accentColor.toUpperCase() === preset.hex
                          ? "border-white scale-110"
                          : "border-border-subtle"
                      }`}
                      style={{ backgroundColor: preset.hex }}
                    />
                  ))}
                  <input
                    type="text"
                    aria-label="Custom Accent Hex"
                    value={draft.appearance.accentColor}
                    onChange={(e) =>
                      updateDraft((s) => {
                        s.appearance.accentColor = e.target.value;
                        return s;
                      })
                    }
                    className="h-7 w-24 px-2 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                  />
                </div>
              </SettingRow>

              <SettingRow label="Application Font Size" description="Base interface text size (11px–18px; default 13px).">
                <input
                  type="number"
                  min={11}
                  max={18}
                  aria-label="Application Font Size"
                  value={draft.appearance.fontSize}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.appearance.fontSize = Number(e.target.value) || 13;
                      return s;
                    })
                  }
                  className="h-8 w-20 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>

              <SettingRow label="Code / Editor Font" description="Monospace font family for code, logs, and technical readouts.">
                <select
                  aria-label="Code Font"
                  value={draft.appearance.editorFont}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.appearance.editorFont = e.target.value;
                      return s;
                    })
                  }
                  className="h-8 px-2.5 bg-app border border-border-subtle text-secondary text-fg-primary"
                >
                  <option value="JetBrains Mono">JetBrains Mono</option>
                  <option value="Cascadia Mono">Cascadia Mono</option>
                  <option value="Consolas">Consolas</option>
                </select>
              </SettingRow>

              <SettingRow label="Windows Display Scaling Preset" description="Validated scaling target (100%–200%).">
                <select
                  aria-label="Interface Scaling"
                  value={draft.appearance.interfaceScale}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.appearance.interfaceScale = Number(e.target.value) as typeof s.appearance.interfaceScale;
                      return s;
                    })
                  }
                  className="h-8 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                >
                  {[100, 125, 150, 175, 200].map((v) => (
                    <option key={v} value={v}>{v}%</option>
                  ))}
                </select>
              </SettingRow>

              <SettingRow label="Reduced Motion" description="Disable non-essential animations and transitions.">
                <input
                  type="checkbox"
                  aria-label="Reduced Motion"
                  checked={draft.appearance.reducedMotion}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.appearance.reducedMotion = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>

              <SettingRow label="Workspace Layout" description="Restore default panel visibility, split views, and tabs.">
                <button
                  type="button"
                  onClick={resetLayout}
                  className="px-3 py-1.5 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
                >
                  Reset Layout
                </button>
              </SettingRow>
            </div>
          )}

          {activeCategory === "engine" && (
            <div className="space-y-4">
              <div className="p-3.5 bg-panel-secondary border border-border-subtle flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-0.5 max-w-2xl">
                  <div className="text-secondary font-medium text-fg-primary">
                    External REA Engine Bridge
                  </div>
                  <div className="text-[12px] text-fg-muted">
                    {engineHealth?.status.summary ?? engineStatus?.summary}
                  </div>
                  {engineHealth && (
                    <div className="font-mono text-[11px] text-fg-muted">
                      Correlation: {engineHealth.correlationId} · Latency: {engineHealth.latencyMs} ms
                      {engineHealth.status.engineVersion
                        ? ` · ${engineHealth.status.engineVersion}`
                        : ""}
                    </div>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <StatusPill
                    variant={
                      engineHealth?.status.state === "connected_read_only" ? "success" : "warning"
                    }
                  >
                    {engineHealth?.status.state === "connected_read_only"
                      ? "Connected (Read-Only)"
                      : "Offline"}
                  </StatusPill>
                  <button
                    type="button"
                    disabled={checkingEngine}
                    onClick={() => void checkEngineHealth()}
                    className="px-2.5 py-1 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
                  >
                    {checkingEngine ? "Testing..." : "Test Connection"}
                  </button>
                </div>
              </div>

              <SettingRow
                label="Engine Connection Mode"
                description="Use WSL2 Read-Only Bridge for live inspection, or Offline-Only Mode to work strictly with local projects and cached reports."
              >
                <select
                  aria-label="Engine Connection Mode"
                  value={draft.engine.engineMode}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.engine.engineMode = e.target.value as typeof s.engine.engineMode;
                      return s;
                    })
                  }
                  className="h-8 px-2.5 bg-app border border-border-subtle text-secondary text-fg-primary"
                >
                  <option value="wsl2-bridge">WSL2 Read-Only Bridge</option>
                  <option value="offline-only">Offline-Only Mode</option>
                </select>
              </SettingRow>

              <SettingRow label="Target WSL Distribution" description="Configurable Linux environment hosting REA Autopilot.">
                <input
                  type="text"
                  value={draft.engine.wslDistro}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.engine.wslDistro = e.target.value;
                      return s;
                    })
                  }
                  className="h-8 w-56 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Controller Path (Read-Only)" description="Path to existing read-only REA controller inside WSL2.">
                <input
                  type="text"
                  value={draft.engine.reaControllerPath}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.engine.reaControllerPath = e.target.value;
                      return s;
                    })
                  }
                  className="h-8 w-72 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow
                label="REA Autopilot V2 Engine Path"
                description="Optional explicit WSL2 path to rea_autopilot.py. Leave blank to auto-resolve from WSL $HOME."
              >
                <input
                  type="text"
                  value={draft.engine.reaEnginePath}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.engine.reaEnginePath = e.target.value;
                      return s;
                    })
                  }
                  placeholder="Auto-resolved from WSL $HOME"
                  className="h-8 w-72 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Request Timeout (Seconds)" description="Maximum duration before cancelling hung bridge calls.">
                <input
                  type="number"
                  min={5}
                  max={300}
                  value={draft.engine.requestTimeoutSecs}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.engine.requestTimeoutSecs = Number(e.target.value) || 30;
                      return s;
                    })
                  }
                  className="h-8 w-24 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>
            </div>
          )}

          {activeCategory === "ai" && (
            <div className="space-y-4">
              <div className="p-3.5 bg-panel-secondary border border-border-subtle flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-0.5 max-w-2xl">
                  <div className="text-secondary font-medium text-fg-primary">
                    Local Ollama AI Runtime (Zero Auto-Downloads)
                  </div>
                  <div className="text-[12px] text-fg-muted">
                    {aiRuntime?.statusMessage ??
                      "Click Detect Local Runtime to probe existing installed models on 127.0.0.1."}
                  </div>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <StatusPill variant={aiRuntime?.reachable ? "success" : "warning"}>
                    {aiRuntime?.reachable
                      ? `Connected (${aiRuntime.models.length} models)`
                      : aiRuntime?.installed
                        ? "Stopped"
                        : "Offline"}
                  </StatusPill>
                  {aiRuntime?.installed && !aiRuntime.reachable && (
                    <button
                      type="button"
                      disabled={detectingAi}
                      onClick={() => void startLocalOllama()}
                      className="px-2.5 py-1 border border-accent/60 bg-accent-muted text-secondary text-fg-primary hover:bg-accent hover:text-white disabled:opacity-50"
                    >
                      {detectingAi ? "Starting..." : "Start Local Ollama"}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={detectingAi}
                    onClick={() => void detectAiRuntime()}
                    className="px-2.5 py-1 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
                  >
                    {detectingAi ? "Detecting..." : "Detect Local Runtime"}
                  </button>
                </div>
              </div>

              {aiRuntime && aiRuntime.models.length > 0 && (
                <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-2">
                  <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                    Installed Local Models (Click to set Preferred Model)
                  </div>
                  <div className="flex flex-wrap gap-1.5">
                    {aiRuntime.models.map((m) => (
                      <button
                        key={m.name}
                        type="button"
                        onClick={() =>
                          updateDraft((s) => {
                            s.ai.preferredModel = m.name;
                            return s;
                          })
                        }
                        className={`px-2.5 py-1 font-mono text-[11px] border transition-colors duration-fast ${
                          draft.ai.preferredModel === m.name
                            ? "border-accent bg-accent-muted text-fg-primary"
                            : "border-border-subtle bg-panel-primary text-fg-secondary hover:bg-hover"
                        }`}
                      >
                        {m.name} {m.parameterSize ? `(${m.parameterSize})` : ""}
                      </button>
                    ))}
                  </div>
                </div>
              )}

              <SettingRow label="Local Runtime Endpoint" description="Restricted to loopback (127.0.0.1) while Local-Only Operation is active.">
                <input
                  type="text"
                  value={draft.ai.localEndpoint}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.ai.localEndpoint = e.target.value;
                      return s;
                    })
                  }
                  className="h-8 w-64 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Preferred Local Model" description="Auto-discovered from existing Ollama models (Antibits never installs models automatically).">
                <input
                  type="text"
                  value={draft.ai.preferredModel}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.ai.preferredModel = e.target.value;
                      return s;
                    })
                  }
                  placeholder="Auto-select installed local model"
                  className="h-8 w-64 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Include Active Project Context" description="Automatically provides sanitized active project metadata (wrapped as untrusted data).">
                <input
                  type="checkbox"
                  checked={draft.ai.includeProjectContext}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.ai.includeProjectContext = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
              <SettingRow label="Context Window Budget" description="Target token window when communicating with local models.">
                <input
                  type="number"
                  min={2048}
                  max={65536}
                  step={1024}
                  value={draft.ai.maxContextTokens}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.ai.maxContextTokens = Number(e.target.value) || 16384;
                      return s;
                    })
                  }
                  className="h-8 w-28 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>
            </div>
          )}

          {activeCategory === "tools" && (
            <div className="space-y-4">
              <div className="p-3.5 bg-panel-secondary border border-border-subtle flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-0.5 max-w-2xl">
                  <div className="text-secondary font-medium text-fg-primary">
                    Trusted Dependency Management &amp; Repair Policy
                  </div>
                  <div className="text-[12px] text-fg-muted">
                    Allowlisted official sources only (Microsoft winget SHA-256 &amp; Ubuntu APT GPG). Verified tools are never reinstalled, downgraded, or altered silently, and elevation stays strictly scoped.
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => useWorkspaceStore.getState().openTab("tool-manager")}
                  className="px-3 py-1.5 border border-accent/60 bg-accent-muted text-secondary text-fg-primary hover:bg-accent hover:text-white transition-colors duration-fast"
                >
                  Open Tool &amp; Dependency Manager
                </button>
              </div>
              <SettingRow label="Prefer Existing Operational Installations" description="Never reinstall or downgrade verified tools automatically.">
                <input
                  type="checkbox"
                  checked={draft.tools.preferExistingInstallations}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.tools.preferExistingInstallations = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
              <SettingRow label="Verify Tools on Startup" description="Disabled by default to preserve fast warm startup (<3s).">
                <input
                  type="checkbox"
                  checked={draft.tools.verifyOnStartup}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.tools.verifyOnStartup = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
            </div>
          )}

          {activeCategory === "workspace" && (
            <div className="space-y-4">
              <SettingRow label="Projects Root" description="Directory where `.antibits` metadata workspaces are stored separately from original files.">
                <input
                  type="text"
                  value={draft.workspace.projectsRoot}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.workspace.projectsRoot = e.target.value;
                      return s;
                    })
                  }
                  placeholder="Default AppData / User Workspace"
                  className="h-8 w-72 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Temporary Artifact Retention (Days)" description="Retention window before temporary scratch artifacts are eligible for cleanup.">
                <input
                  type="number"
                  min={1}
                  max={365}
                  value={draft.workspace.retentionDays}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.workspace.retentionDays = Number(e.target.value) || 30;
                      return s;
                    })
                  }
                  className="h-8 w-24 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>
              <SettingRow
                label="Managed Temporary Storage Cleanup"
                description="Safely removes expired Antibits staging and crash-log files older than the retention window. User projects and original binaries are never touched."
              >
                <button
                  type="button"
                  disabled={runningCleanup}
                  onClick={async () => {
                    setRunningCleanup(true);
                    try {
                      const res = await ipc.runRetentionCleanup();
                      setCleanupResult(res);
                      pushNotification({
                        level: "success",
                        title: "Retention Cleanup Completed",
                        message: res.message,
                      });
                      void refreshLogs();
                    } catch (err) {
                      const e = normalizeAppError(err);
                      pushNotification({ level: "error", title: "Cleanup Failed", message: e.message });
                    } finally {
                      setRunningCleanup(false);
                    }
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
                >
                  <Trash2 className="h-3.5 w-3.5 text-accent" />
                  {runningCleanup ? "Scanning..." : "Run Temporary Storage Cleanup"}
                </button>
              </SettingRow>
              {cleanupResult && (
                <div className="p-3 bg-panel-primary border border-border-subtle font-mono text-[11px] text-fg-secondary">
                  {cleanupResult.message}
                </div>
              )}
            </div>
          )}

          {activeCategory === "performance" && (
            <div className="space-y-4">
              <SettingRow label="Max Concurrent Jobs" description="Limits parallel backend engine tasks (1–8).">
                <input
                  type="number"
                  min={1}
                  max={8}
                  value={draft.performance.maxConcurrentJobs}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.performance.maxConcurrentJobs = Number(e.target.value) || 2;
                      return s;
                    })
                  }
                  className="h-8 w-20 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="CPU Usage Limit (%)" description="Soft scheduling cap for future analysis jobs (10%–100%).">
                <input
                  type="number"
                  min={10}
                  max={100}
                  value={draft.performance.cpuLimitPercent}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.performance.cpuLimitPercent = Number(e.target.value) || 80;
                      return s;
                    })
                  }
                  className="h-8 w-20 px-2.5 bg-app border border-border-subtle font-mono text-secondary text-fg-primary"
                />
              </SettingRow>
              <SettingRow label="Status Bar Resource Monitoring" description="Display measured host CPU and RAM telemetry in the status bar.">
                <input
                  type="checkbox"
                  checked={draft.performance.enableResourceMonitoring}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.performance.enableResourceMonitoring = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
            </div>
          )}

          {activeCategory === "privacy" && (
            <div className="space-y-4">
              <SettingRow label="Local-Only Operation" description="Prevents sending project information to non-local endpoints.">
                <input
                  type="checkbox"
                  checked={draft.privacySecurity.localOnlyOperation}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.privacySecurity.localOnlyOperation = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
              <SettingRow label="Require Explicit Approval Before Execution" description="Enforces review before starting analysis or sandbox workflows.">
                <input
                  type="checkbox"
                  checked={draft.privacySecurity.requireExecutionApproval}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.privacySecurity.requireExecutionApproval = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
              <SettingRow label="Redact Sensitive Strings in Logs" description="Automatically masks tokens, secrets, and credentials in diagnostic logs.">
                <input
                  type="checkbox"
                  checked={draft.privacySecurity.redactSensitiveLogs}
                  onChange={(e) =>
                    updateDraft((s) => {
                      s.privacySecurity.redactSensitiveLogs = e.target.checked;
                      return s;
                    })
                  }
                  className="h-4 w-4 accent-[var(--accent)]"
                />
              </SettingRow>
              <SettingRow label="Cloud Telemetry" description="Antibits collects zero telemetry or analytics by default.">
                <StatusPill variant="success">Disabled</StatusPill>
              </SettingRow>

              {/* AAA Core Security & Cryptographic Audit Chain Panel */}
              <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <ShieldCheck className="h-4 w-4 text-status-success" />
                    <span className="text-secondary font-medium text-fg-primary">
                      Core Security Hardening &amp; Tamper-Evident Audit Chain
                    </span>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      disabled={verifyingAudit}
                      onClick={async () => {
                        setVerifyingAudit(true);
                        try {
                          const res = await ipc.verifyAuditChain();
                          setAuditResult(res);
                          const st = await ipc.getCoreSecurityStatus();
                          setSecurityStatus(st);
                          pushNotification({
                            level: res.valid ? "success" : "error",
                            title: res.valid ? "Audit Hash Chain Verified" : "Tamper Detected",
                            message: res.detail,
                          });
                          void refreshLogs();
                        } finally {
                          setVerifyingAudit(false);
                        }
                      }}
                      className="px-2.5 py-1 border border-accent/60 bg-accent-muted text-[12px] text-fg-primary hover:bg-accent hover:text-white disabled:opacity-50"
                    >
                      {verifyingAudit ? "Verifying..." : "Verify Audit Chain"}
                    </button>
                    <button
                      type="button"
                      disabled={exportingDiag}
                      onClick={async () => {
                        setExportingDiag(true);
                        try {
                          const res = await ipc.exportSupportDiagnostics();
                          setDiagExport(res);
                          pushNotification({
                            level: "success",
                            title: "Support Diagnostics Exported",
                            message: `Saved ${res.sizeBytes} bytes to ${res.outputPath}`,
                          });
                          void refreshLogs();
                        } finally {
                          setExportingDiag(false);
                        }
                      }}
                      className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover disabled:opacity-50"
                    >
                      <Download className="h-3.5 w-3.5 text-accent" />
                      {exportingDiag ? "Exporting..." : "Export Support Diagnostics"}
                    </button>
                  </div>
                </div>

                {securityStatus && (
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-[11px] font-mono">
                    <div className="p-2 bg-panel-primary border border-border-subtle">
                      <div className="text-fg-muted">SQLite Integrity</div>
                      <div className={securityStatus.dbIntegrityOk ? "text-status-success" : "text-status-error"}>
                        Schema v{securityStatus.schemaVersion} ({securityStatus.dbIntegrityDetail})
                      </div>
                    </div>
                    <div className="p-2 bg-panel-primary border border-border-subtle">
                      <div className="text-fg-muted">Windows DPAPI Vault</div>
                      <div className="text-status-success">
                        {securityStatus.dpapiVaultAvailable ? "Native crypt32 Active" : "Unavailable"}
                      </div>
                    </div>
                    <div className="p-2 bg-panel-primary border border-border-subtle">
                      <div className="text-fg-muted">Single-Instance Guard</div>
                      <div className="text-fg-primary">
                        {securityStatus.singleInstancePrimary ? "Primary Lock Active" : "Secondary Instance"}
                      </div>
                    </div>
                    <div className="p-2 bg-panel-primary border border-border-subtle">
                      <div className="text-fg-muted">Audit Hash Chain</div>
                      <div className={securityStatus.auditChainValid ? "text-status-success" : "text-status-error"}>
                        {securityStatus.auditChainValid ? "VALID" : "BROKEN"} ({securityStatus.auditChainEntries} rows)
                      </div>
                    </div>
                  </div>
                )}

                {auditResult && (
                  <div className="p-2.5 bg-panel-primary border border-border-subtle space-y-1 font-mono text-[11px]">
                    <div className={auditResult.valid ? "text-status-success" : "text-status-error"}>
                      {auditResult.detail}
                    </div>
                    <div className="text-fg-muted break-all">
                      SHA-256 Head: {auditResult.headHash}
                    </div>
                  </div>
                )}

                {diagExport && (
                  <div className="p-2.5 bg-panel-primary border border-border-subtle space-y-0.5 font-mono text-[11px] text-fg-secondary">
                    <div className="text-status-success">
                      Exported Redacted Diagnostics ({diagExport.sizeBytes} bytes)
                    </div>
                    <div className="break-all text-fg-muted">Path: {diagExport.outputPath}</div>
                    <div className="break-all text-fg-muted">SHA-256: {diagExport.sha256}</div>
                  </div>
                )}
              </div>
            </div>
          )}

          {activeCategory === "about" && (
            <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3 text-secondary">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2.5">
                  <AntibitsLogo variant="compact" size={20} />
                  <StatusPill variant="accent">v{metadata?.version ?? "0.1.0"}</StatusPill>
                  <StatusPill variant="neutral">AGPL-3.0</StatusPill>
                </div>
                <button
                  type="button"
                  onClick={() => void ipc.openGithubRepository()}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:border-[#00E5A3]/60 hover:bg-hover"
                >
                  <GitHubMarkIcon className="h-3.5 w-3.5" />
                  <span>Open on GitHub</span>
                </button>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 font-mono text-[12px]">
                <div className="text-fg-muted">Founded &amp; Developed By</div>
                <div className="text-fg-primary font-semibold">PeerG</div>
                <div className="text-fg-muted">Repository</div>
                <div className="text-fg-primary break-all">https://github.com/avda-d-elaha/Antibits</div>
                <div className="text-fg-muted">Release</div>
                <div className="text-fg-primary">{metadata?.phaseLabel ?? "v0.1.0 Public Release — PeerG (AGPL-3.0)"}</div>
                <div className="text-fg-muted">Database Location</div>
                <div className="text-fg-primary break-all">{metadata?.databasePath ?? "Local SQLite"}</div>
                <div className="text-fg-muted">Engine Bridge</div>
                <div className={engineHealth?.status.state === "connected_read_only" ? "text-status-success" : "text-status-warning"}>
                  {engineHealth?.status.state ?? engineStatus?.state ?? "disconnected"}
                </div>
                <div className="text-fg-muted">Core Integrity</div>
                <div className="text-status-success">
                  SQLite Schema v{metadata?.schemaVersion ?? 9} · Strict Single-Instance + DPAPI + Audit Chain Active
                </div>
              </div>
              <div className="p-3 bg-panel-primary border border-status-warning/30 text-[12px] text-fg-muted leading-relaxed">
                <strong className="text-fg-primary">Legal Safety Disclaimer:</strong> Antibits is provided &ldquo;AS IS&rdquo; under the GNU Affero General Public License v3.0 strictly for authorized software diagnostics, binary inspection, and clean-room engineering. <strong className="text-fg-primary">PeerG</strong> assumes zero liability for any illegal or unauthorized use.
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function SettingRow({
  label,
  description,
  children,
}: {
  label: string;
  description: string;
  children: React.ReactNode;
}) {
  return (
    <div className="p-3.5 bg-panel-secondary border border-border-subtle flex flex-wrap items-center justify-between gap-4">
      <div className="space-y-0.5 max-w-lg">
        <div className="text-secondary font-medium text-fg-primary">{label}</div>
        <div className="text-[12px] text-fg-muted">{description}</div>
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}
