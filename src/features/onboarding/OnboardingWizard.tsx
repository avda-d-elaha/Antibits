import { useState } from "react";
import {
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  CheckCircle2,
  Cpu,
  FolderOpen,
  HardDrive,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Wrench,
  X,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { AntibitsLogo } from "@/components/common/AntibitsLogo";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { ParticleWaveform } from "@/components/feedback/ParticleWaveform";
import {
  formatEnvironmentLabel,
  formatStorageBytes,
  healthBadge,
  installBadge,
  integrationBadge,
} from "@/features/tool-manager/toolFormatters";
import type { SetupMode } from "@/types/discovery";

const STEPS = [
  { num: 1 as const, label: "Welcome" },
  { num: 2 as const, label: "System Detection" },
  { num: 3 as const, label: "Tool Discovery" },
  { num: 4 as const, label: "Setup Options" },
  { num: 5 as const, label: "Verification" },
];

export function OnboardingWizard() {
  const wizardOpen = useDiscoveryStore((s) => s.wizardOpen);
  const wizardStep = useDiscoveryStore((s) => s.wizardStep);
  const setWizardOpen = useDiscoveryStore((s) => s.setWizardOpen);
  const setWizardStep = useDiscoveryStore((s) => s.setWizardStep);
  const bundle = useDiscoveryStore((s) => s.bundle);
  const scanning = useDiscoveryStore((s) => s.scanning);
  const progress = useDiscoveryStore((s) => s.progress);
  const error = useDiscoveryStore((s) => s.error);
  const clearError = useDiscoveryStore((s) => s.clearError);
  const runSystemDetection = useDiscoveryStore((s) => s.runSystemDetection);
  const runToolDiscovery = useDiscoveryStore((s) => s.runToolDiscovery);
  const cancelDiscovery = useDiscoveryStore((s) => s.cancelDiscovery);
  const locateTool = useDiscoveryStore((s) => s.locateTool);
  const setupMode = useDiscoveryStore((s) => s.setupMode);
  const setSetupMode = useDiscoveryStore((s) => s.setSetupMode);
  const customSelectedIds = useDiscoveryStore((s) => s.customSelectedIds);
  const toggleCustomComponent = useDiscoveryStore((s) => s.toggleCustomComponent);
  const setupPlan = useDiscoveryStore((s) => s.setupPlan);
  const refreshSetupPlan = useDiscoveryStore((s) => s.refreshSetupPlan);
  const completeOnboarding = useDiscoveryStore((s) => s.completeOnboarding);

  const metadata = useWorkspaceStore((s) => s.metadata);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [locatingToolId, setLocatingToolId] = useState<string | null>(null);
  const [locatePathInput, setLocatePathInput] = useState("");

  if (!wizardOpen) return null;

  const profile = bundle.systemProfile;
  const verification = bundle.verification;

  const handleGetStarted = async () => {
    setWizardStep(2);
    const ok = await runSystemDetection();
    void refreshLogs();
    if (!ok) return;
  };

  const handleOpenExistingWorkspace = async () => {
    await completeOnboarding();
    openTab("welcome");
  };

  const handleProceedToTools = async () => {
    setWizardStep(3);
    if (bundle.tools.length === 0) {
      await runToolDiscovery();
      void refreshLogs();
    }
  };

  const handleProceedToSetupOptions = async () => {
    setWizardStep(4);
    await refreshSetupPlan();
  };

  const handleProceedToVerification = () => {
    setWizardStep(5);
  };

  const handleLocateSubmit = async (toolId: string) => {
    const ok = await locateTool(toolId, locatePathInput);
    if (ok) {
      setLocatingToolId(null);
      setLocatePathInput("");
      void refreshLogs();
    }
  };

  return (
    <div
      className="fixed inset-x-0 top-[var(--height-topbar)] bottom-[var(--height-statusbar)] z-40 bg-app flex flex-col overflow-hidden"
      role="dialog"
      aria-modal="true"
      aria-label="Antibits First-Launch Setup Wizard"
    >
      {/* Top Stepper Header */}
      <div className="h-12 px-6 border-b border-border-subtle bg-sidebar flex items-center justify-between shrink-0">
        <div className="flex items-center gap-3">
          <span className="text-section font-semibold tracking-tight text-fg-primary">
            Antibits Setup
          </span>
          <span className="font-mono text-[11px] text-fg-muted">
            v{metadata?.version ?? "0.1.0"}
          </span>
        </div>

        <ol className="hidden md:flex items-center gap-2 text-[12px]">
          {STEPS.map((s) => {
            const active = wizardStep === s.num;
            const done = wizardStep > s.num;
            return (
              <li key={s.num} className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={scanning || (s.num > 2 && !profile && s.num !== wizardStep)}
                  onClick={() => setWizardStep(s.num)}
                  className={`inline-flex items-center gap-1.5 px-2 py-1 border transition-colors duration-fast disabled:opacity-40 ${
                    active
                      ? "border-accent bg-accent-muted text-fg-primary"
                      : done
                        ? "border-status-success/35 bg-status-success/10 text-status-success"
                        : "border-border-subtle bg-panel-primary text-fg-muted"
                  }`}
                >
                  <span className="font-mono text-[10px]">0{s.num}</span>
                  <span>{s.label}</span>
                </button>
              </li>
            );
          })}
        </ol>

        <button
          type="button"
          onClick={() => setWizardOpen(false)}
          title="Close Setup Wizard and enter workspace"
          aria-label="Close Setup Wizard"
          className="p-1.5 text-fg-muted hover:text-fg-primary hover:bg-hover transition-colors duration-fast"
        >
          <X className="h-4 w-4" />
        </button>
      </div>

      {/* Main Wizard Body */}
      <div className="flex-1 overflow-y-auto p-6 md:p-8">
        <div className="max-w-4xl mx-auto space-y-5">
          {error && <ErrorBanner error={error} onDismiss={clearError} />}

          {/* STEP 1 — WELCOME */}
          {wizardStep === 1 && (
            <div className="py-6 max-w-2xl mx-auto space-y-5">
              <div className="space-y-3 border-b border-border-subtle pb-5">
                <div className="flex flex-wrap items-center gap-3">
                  <AntibitsLogo variant="compact" size={24} />
                  <StatusPill variant="accent">v{metadata?.version ?? "0.1.0"}</StatusPill>
                  <StatusPill variant="neutral">By PeerG · AGPL-3.0</StatusPill>
                  <StatusPill variant="neutral">Windows 11 x64</StatusPill>
                </div>
                <p className="text-[14px] text-fg-secondary leading-relaxed">
                  A unified, local-first desktop workstation for authorized software analysis,
                  offline mathematical &amp; PE32+ diagnostics, environment management, isolated Sandbox
                  tracing, and two-wall clean-room engineering.
                </p>
              </div>

              <div className="p-3.5 bg-panel-secondary border border-status-warning/35 text-[12px] text-fg-secondary leading-relaxed">
                <strong className="text-fg-primary">Authorized-Use &amp; Legal Safety Disclaimer:</strong>{" "}
                Antibits is provided &ldquo;AS IS&rdquo; under GNU AGPL-3.0 strictly for authorized software diagnostics,
                compatibility testing, and clean-room engineering. You are solely responsible for ensuring lawful
                permission before analyzing any file or application. <strong className="text-fg-primary">PeerG</strong>{" "}
                accepts zero liability for illegal or unauthorized use.
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-secondary">
                <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
                  <div className="text-fg-primary font-medium">Reuse Verified Tools</div>
                  <p className="text-[12px] text-fg-muted">
                    Detects existing REA, WSL2, Ghidra, Sandbox, and Ollama installations without reinstalling or altering them.
                  </p>
                </div>
                <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
                  <div className="text-fg-primary font-medium">Honest 3-State Tracking</div>
                  <p className="text-[12px] text-fg-muted">
                    Separates Installed, Working, and Integrated statuses so missing or unconfigured tools are always transparent.
                  </p>
                </div>
                <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
                  <div className="text-fg-primary font-medium">Local-First Security</div>
                  <p className="text-[12px] text-fg-muted">
                    Zero full-disk scans, zero auto-execution of binaries, and zero cloud telemetry by default.
                  </p>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-3 pt-2">
                <button
                  type="button"
                  onClick={() => void handleGetStarted()}
                  className="inline-flex items-center gap-2 px-5 py-2.5 bg-accent text-white text-app font-medium hover:opacity-90 transition-opacity duration-fast"
                >
                  <span>Get Started</span>
                  <ArrowRight className="h-4 w-4" />
                </button>
                <button
                  type="button"
                  onClick={() => void handleOpenExistingWorkspace()}
                  className="inline-flex items-center gap-2 px-4 py-2.5 bg-panel-secondary border border-border-subtle text-app text-fg-primary hover:bg-hover transition-colors duration-fast"
                >
                  <FolderOpen className="h-4 w-4 text-fg-secondary" />
                  <span>Open Existing Workspace</span>
                </button>
              </div>
            </div>
          )}

          {/* STEP 2 — SYSTEM DETECTION */}
          {wizardStep === 2 && (
            <div className="space-y-5">
              <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle pb-4">
                <div>
                  <h2 className="text-page font-semibold text-fg-primary">Step 2 — System Detection</h2>
                  <p className="text-secondary text-fg-secondary">
                    Inspecting hardware resources, WSL2 Linux distributions, virtualization, Windows Sandbox, existing REA Autopilot, and Ollama AI runtime.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  {scanning ? (
                    <button
                      type="button"
                      onClick={() => void cancelDiscovery()}
                      className="px-3 py-1.5 border border-status-error/40 bg-status-error/10 text-status-error text-secondary hover:bg-status-error/20"
                    >
                      Cancel Scan
                    </button>
                  ) : (
                    <button
                      type="button"
                      onClick={() => void runSystemDetection()}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      Re-run Detection
                    </button>
                  )}
                </div>
              </div>

              {scanning && (
                <div className="p-4 bg-panel-secondary border border-accent/40 space-y-2.5">
                  <div className="flex items-center justify-between gap-3">
                    <ParticleWaveform
                      active
                      label={progress?.label ?? "Running live environment probes..."}
                    />
                    {progress && (
                      <span className="font-mono text-[11px] text-fg-secondary">
                        Probe {progress.step} / {progress.totalSteps}
                      </span>
                    )}
                  </div>
                  {progress?.detail && (
                    <p className="font-mono text-[11px] text-fg-muted">{progress.detail}</p>
                  )}
                </div>
              )}

              {profile && (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-secondary">
                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="flex items-center gap-2 text-fg-primary font-medium">
                      <Cpu className="h-4 w-4 text-accent" />
                      Operating System & Processor
                    </div>
                    <div className="grid grid-cols-[110px_1fr] gap-y-1 font-mono text-[12px]">
                      <span className="text-fg-muted">OS</span>
                      <span className="text-fg-primary">{profile.osName} ({profile.osVersion})</span>
                      <span className="text-fg-muted">Architecture</span>
                      <span className="text-fg-primary">{profile.osArch}</span>
                      <span className="text-fg-muted">CPU</span>
                      <span className="text-fg-primary">{profile.cpuBrand}</span>
                      <span className="text-fg-muted">Resources</span>
                      <span className="text-fg-primary">
                        {profile.cpuPhysicalCores} physical cores / {profile.cpuLogicalThreads} threads
                      </span>
                      <span className="text-fg-muted">Memory</span>
                      <span className="text-fg-primary">
                        {(profile.availableMemoryMb / 1024).toFixed(1)} GB available /{" "}
                        {(profile.totalMemoryMb / 1024).toFixed(1)} GB installed
                      </span>
                    </div>
                  </div>

                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="flex items-center gap-2 text-fg-primary font-medium">
                      <HardDrive className="h-4 w-4 text-accent" />
                      GPUs & Available Storage
                    </div>
                    <div className="space-y-1.5 font-mono text-[12px]">
                      {profile.gpus.length === 0 ? (
                        <div className="text-fg-muted">GPU telemetry unavailable from CIM query.</div>
                      ) : (
                        profile.gpus.map((g, i) => (
                          <div key={i} className="text-fg-primary">
                            {g.name}
                            {g.driverVersion && (
                              <span className="text-fg-muted text-[11px]"> · drv {g.driverVersion}</span>
                            )}
                          </div>
                        ))
                      )}
                      <div className="pt-1.5 border-t border-border-subtle flex flex-wrap gap-2">
                        {profile.drives.map((d) => (
                          <span
                            key={d.mountPoint}
                            className="px-2 py-0.5 bg-panel-primary border border-border-subtle text-[11px] text-fg-secondary"
                          >
                            {d.mountPoint} {d.freeGb.toFixed(1)} GB free / {d.totalGb.toFixed(0)} GB
                          </span>
                        ))}
                      </div>
                    </div>
                  </div>

                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2 text-fg-primary font-medium">
                        <ShieldCheck className="h-4 w-4 text-accent" />
                        WSL2, Virtualization & REA Autopilot
                      </div>
                      <StatusPill variant={profile.reaInstallation.detected ? "success" : "warning"}>
                        {profile.reaInstallation.detected ? "REA Detected" : "REA Not Found"}
                      </StatusPill>
                    </div>
                    <div className="grid grid-cols-[130px_1fr] gap-y-1 font-mono text-[12px]">
                      <span className="text-fg-muted">WSL2</span>
                      <span className="text-fg-primary">
                        {profile.wslAvailable
                          ? profile.wslDistros.map((d) => `${d.name} (v${d.version}, ${d.state})`).join(", ")
                          : "Unavailable"}
                      </span>
                      <span className="text-fg-muted">Virtualization</span>
                      <span className="text-fg-primary">
                        Hypervisor:{" "}
                        {profile.hypervisorPresent == null
                          ? "Unknown"
                          : profile.hypervisorPresent
                            ? "Active"
                            : "Inactive"}
                      </span>
                      <span className="text-fg-muted">Win Sandbox</span>
                      <span className="text-fg-primary">
                        {profile.windowsSandboxAvailable ? "Available" : "Not Enabled"}
                      </span>
                      <span className="text-fg-muted">REA Controller</span>
                      <span className="text-fg-primary break-all">
                        {profile.reaInstallation.controllerPath ?? "Not detected"}
                      </span>
                      <span className="text-fg-muted">REA Engine V2</span>
                      <span className="text-fg-primary break-all">
                        {profile.reaInstallation.enginePath ?? "Not detected"}
                      </span>
                    </div>
                  </div>

                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-2 text-fg-primary font-medium">
                        <Sparkles className="h-4 w-4 text-accent" />
                        Local AI Runtime (Ollama)
                      </div>
                      <StatusPill variant={profile.ollamaReachable ? "success" : "warning"}>
                        {profile.ollamaReachable
                          ? `${profile.ollamaModels.length} Models Ready`
                          : profile.ollamaInstalled
                            ? "Installed (Offline)"
                            : "Not Installed"}
                      </StatusPill>
                    </div>
                    <div className="font-mono text-[12px] text-fg-secondary">
                      {profile.ollamaVersion ?? "Version unavailable"} · {profile.ollamaEndpoint}
                    </div>
                    {profile.ollamaModels.length > 0 ? (
                      <div className="flex flex-wrap gap-1.5 pt-1">
                        {profile.ollamaModels.map((m) => (
                          <span
                            key={m.name}
                            className="px-2 py-0.5 bg-panel-primary border border-border-subtle font-mono text-[11px] text-fg-primary"
                          >
                            {m.name} ({formatStorageBytes(m.sizeBytes)})
                          </span>
                        ))}
                      </div>
                    ) : (
                      <p className="text-[12px] text-fg-muted">
                        No local models reported. Antibits never downloads AI models automatically.
                      </p>
                    )}
                  </div>
                </div>
              )}
            </div>
          )}

          {/* STEP 3 — TOOL DISCOVERY */}
          {wizardStep === 3 && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle pb-4">
                <div>
                  <h2 className="text-page font-semibold text-fg-primary">Step 3 — Tool Discovery</h2>
                  <p className="text-secondary text-fg-secondary">
                    Scoped discovery across Windows PATH, REA-Sandbox manifests, WSL2 Ubuntu, Ollama registry, and custom user paths (no unrestricted full-disk scan).
                  </p>
                </div>
                <button
                  type="button"
                  disabled={scanning}
                  onClick={() => void runToolDiscovery()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
                  {scanning ? "Discovering..." : "Rescan Tools"}
                </button>
              </div>

              {scanning && (
                <div className="p-3.5 bg-panel-secondary border border-accent/40 flex items-center justify-between">
                  <ParticleWaveform
                    active
                    label={progress?.label ?? "Discovering installed tools..."}
                  />
                  {progress && (
                    <span className="font-mono text-[11px] text-fg-secondary">
                      Step {progress.step} / {progress.totalSteps}
                    </span>
                  )}
                </div>
              )}

              {bundle.tools.length > 0 && (
                <div className="border border-border-subtle overflow-x-auto">
                  <table className="w-full text-left border-collapse text-secondary">
                    <thead>
                      <tr className="bg-panel-secondary border-b border-border-subtle text-[11px] uppercase tracking-wider text-fg-muted">
                        <th className="py-2 px-3">Component</th>
                        <th className="py-2 px-3">Environment</th>
                        <th className="py-2 px-3">1. Installed</th>
                        <th className="py-2 px-3">2. Working</th>
                        <th className="py-2 px-3">3. Integrated</th>
                        <th className="py-2 px-3 text-right">Locate</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border-subtle">
                      {bundle.tools.map((t) => {
                        const inst = installBadge(t.installed);
                        const hlth = healthBadge(t.working);
                        const intg = integrationBadge(t.integrated);
                        return (
                          <tr key={t.id} className="hover:bg-hover/30">
                            <td className="py-2 px-3">
                              <div className="font-medium text-fg-primary">{t.displayName}</div>
                              <div className="font-mono text-[10px] text-fg-muted truncate max-w-[280px]">
                                {t.currentVersion ?? t.installationPath ?? t.categoryLabel}
                              </div>
                            </td>
                            <td className="py-2 px-3 font-mono text-[11px] text-fg-secondary whitespace-nowrap">
                              {formatEnvironmentLabel(t.environment)}
                            </td>
                            <td className="py-2 px-3 whitespace-nowrap">
                              <StatusPill variant={inst.variant}>{inst.label}</StatusPill>
                            </td>
                            <td className="py-2 px-3 whitespace-nowrap">
                              <StatusPill variant={hlth.variant}>{hlth.label}</StatusPill>
                            </td>
                            <td className="py-2 px-3 whitespace-nowrap">
                              <StatusPill variant={intg.variant}>{intg.label}</StatusPill>
                            </td>
                            <td className="py-2 px-3 text-right whitespace-nowrap">
                              <button
                                type="button"
                                onClick={() => {
                                  setLocatingToolId(t.id);
                                  setLocatePathInput(t.installationPath ?? "");
                                }}
                                className="text-[11px] text-accent hover:underline"
                              >
                                Locate...
                              </button>
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}

              {locatingToolId && (
                <div className="p-3.5 bg-panel-elevated border border-accent/50 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-secondary font-medium text-fg-primary">
                      Manually Locate Installation ({locatingToolId})
                    </span>
                    <button
                      type="button"
                      onClick={() => setLocatingToolId(null)}
                      className="text-fg-muted hover:text-fg-primary"
                    >
                      <X className="h-3.5 w-3.5" />
                    </button>
                  </div>
                  <div className="flex gap-2">
                    <input
                      type="text"
                      value={locatePathInput}
                      onChange={(e) => setLocatePathInput(e.target.value)}
                      placeholder="Enter absolute Windows path or WSL /path..."
                      className="flex-1 h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                    />
                    <button
                      type="button"
                      onClick={async () => {
                        const picked = await ipc.browseFileOrFolder(false);
                        if (picked) setLocatePathInput(picked);
                      }}
                      className="px-3 h-8 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
                    >
                      Browse...
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleLocateSubmit(locatingToolId)}
                      className="px-3 h-8 bg-accent text-white text-secondary hover:opacity-90"
                    >
                      Save & Verify
                    </button>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* STEP 4 — SETUP OPTIONS */}
          {wizardStep === 4 && (
            <div className="space-y-5">
              <div className="border-b border-border-subtle pb-4">
                <h2 className="text-page font-semibold text-fg-primary">Step 4 — Setup Options</h2>
                <p className="text-secondary text-fg-secondary">
                  Select how Antibits should configure your environment. Existing verified tools are always reused and never overwritten.
                </p>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-3 gap-3">
                {(
                  [
                    {
                      id: "recommended" as SetupMode,
                      title: "A. Recommended Setup",
                      desc: "Reuse operational installations, identify only missing essential dependencies, and exclude redundant or optional tools.",
                    },
                    {
                      id: "custom" as SetupMode,
                      title: "B. Custom Setup",
                      desc: "Choose individual components with dependency visibility, storage estimates, and compatibility guards.",
                    },
                    {
                      id: "use_existing" as SetupMode,
                      title: "C. Use Existing Setup",
                      desc: "Zero downloads and zero installations. Use currently verified capabilities and configure later.",
                    },
                  ] as const
                ).map((opt) => {
                  const selected = setupMode === opt.id;
                  return (
                    <button
                      key={opt.id}
                      type="button"
                      onClick={() => void setSetupMode(opt.id)}
                      aria-pressed={selected}
                      className={`p-4 text-left border transition-colors duration-fast space-y-1.5 ${
                        selected
                          ? "border-accent bg-accent-muted"
                          : "border-border-subtle bg-panel-secondary hover:bg-hover"
                      }`}
                    >
                      <div className="text-section font-medium text-fg-primary">{opt.title}</div>
                      <p className="text-[12px] text-fg-secondary leading-relaxed">{opt.desc}</p>
                    </button>
                  );
                })}
              </div>

              {setupPlan && (
                <div className="space-y-3">
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-secondary">
                    <div className="p-3 bg-panel-secondary border border-border-subtle">
                      <div className="text-[11px] text-fg-muted">Reused Operational</div>
                      <div className="font-mono text-[18px] text-status-success mt-0.5">
                        {setupPlan.reusableCount}
                      </div>
                    </div>
                    <div className="p-3 bg-panel-secondary border border-border-subtle">
                      <div className="text-[11px] text-fg-muted">Missing Essential</div>
                      <div className="font-mono text-[18px] text-fg-primary mt-0.5">
                        {setupPlan.missingEssentialCount}
                      </div>
                    </div>
                    <div className="p-3 bg-panel-secondary border border-border-subtle">
                      <div className="text-[11px] text-fg-muted">Est. Download Size</div>
                      <div className="font-mono text-[18px] text-fg-primary mt-0.5">
                        {formatStorageBytes(setupPlan.totalDownloadBytes)}
                      </div>
                    </div>
                    <div className="p-3 bg-panel-secondary border border-border-subtle">
                      <div className="text-[11px] text-fg-muted">Est. Install Space</div>
                      <div className="font-mono text-[18px] text-fg-primary mt-0.5">
                        {formatStorageBytes(setupPlan.totalInstallBytes)}
                      </div>
                    </div>
                  </div>

                  {setupPlan.warnings.length > 0 && (
                    <div className="p-3 border border-status-warning/40 bg-panel-secondary space-y-1">
                      <div className="flex items-center gap-1.5 text-secondary font-medium text-status-warning">
                        <AlertTriangle className="h-4 w-4" />
                        Compatibility & Dependency Warnings
                      </div>
                      <ul className="list-disc list-inside text-[12px] text-fg-secondary">
                        {setupPlan.warnings.map((w, i) => (
                          <li key={i}>{w}</li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {setupMode === "custom" && (
                    <div className="border border-border-subtle divide-y divide-border-subtle max-h-60 overflow-y-auto">
                      {setupPlan.items.map((item) => {
                        const isReused = item.action === "reuse";
                        const checked = isReused || customSelectedIds.includes(item.toolId);
                        return (
                          <label
                            key={item.toolId}
                            className={`flex items-center justify-between gap-3 px-3 py-2 text-secondary ${
                              !item.compatible ? "opacity-50 cursor-not-allowed" : "hover:bg-hover/40 cursor-pointer"
                            }`}
                          >
                            <span className="flex items-center gap-2.5 min-w-0">
                              <input
                                type="checkbox"
                                checked={checked}
                                disabled={isReused || !item.compatible}
                                onChange={() => void toggleCustomComponent(item.toolId)}
                                className="h-3.5 w-3.5 accent-[var(--accent)]"
                              />
                              <span className="min-w-0">
                                <span className="text-fg-primary block truncate">{item.displayName}</span>
                                <span className="text-[11px] text-fg-muted block">
                                  {item.incompatibilityReason ?? item.reason}
                                  {item.dependencies.length > 0 && ` · deps: ${item.dependencies.join(", ")}`}
                                </span>
                              </span>
                            </span>
                            <span className="font-mono text-[11px] text-fg-muted shrink-0">
                              {isReused ? "Reused" : formatStorageBytes(item.installBytes)}
                            </span>
                          </label>
                        );
                      })}
                    </div>
                  )}

                  {setupMode === "use_existing" && setupPlan.unavailableFeatures.length > 0 && (
                    <div className="p-3 bg-panel-secondary border border-border-subtle space-y-1 text-secondary">
                      <div className="font-medium text-fg-primary">Currently Unavailable Features</div>
                      <ul className="list-disc list-inside text-[12px] text-fg-muted">
                        {setupPlan.unavailableFeatures.map((u, i) => (
                          <li key={i}>{u}</li>
                        ))}
                      </ul>
                    </div>
                  )}

                  <p className="text-[11px] text-fg-muted border border-border-subtle bg-panel-primary px-3 py-2">
                    {setupPlan.liveInstallationPhaseNote}
                  </p>
                </div>
              )}
            </div>
          )}

          {/* STEP 5 — VERIFICATION */}
          {wizardStep === 5 && (
            <div className="space-y-5">
              <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle pb-4">
                <div>
                  <h2 className="text-page font-semibold text-fg-primary">
                    Step 5 — Environment Verification
                  </h2>
                  <p className="text-secondary text-fg-secondary">
                    {verification?.summaryMessage ??
                      "Review verified components, configuration items, and optional missing dependencies before entering the main workspace."}
                  </p>
                </div>
                <StatusPill variant="success">
                  <CheckCircle2 className="h-3 w-3" />
                  Ready for Workspace
                </StatusPill>
              </div>

              {verification ? (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-secondary">
                  <VerificationBucket
                    title={`Verified Components (${verification.verifiedComponents.length})`}
                    items={verification.verifiedComponents}
                    emptyText="Run Tool Discovery to verify installed components."
                    accentClass="text-status-success"
                  />
                  <VerificationBucket
                    title={`Requires Configuration (${verification.needsConfiguration.length})`}
                    items={verification.needsConfiguration}
                    emptyText="No components currently require manual configuration."
                    accentClass="text-status-warning"
                  />
                  <VerificationBucket
                    title={`Requires Repair (${verification.needsRepair.length})`}
                    items={verification.needsRepair}
                    emptyText="No broken or degraded installations detected."
                    accentClass="text-status-error"
                  />
                  <VerificationBucket
                    title={`Missing Dependencies (${verification.missingDependencies.length})`}
                    items={verification.missingDependencies}
                    emptyText="All checked components are installed."
                    accentClass="text-fg-secondary"
                  />
                  <VerificationBucket
                    title={`Unavailable Capabilities (${verification.unavailableCapabilities.length})`}
                    items={verification.unavailableCapabilities}
                    emptyText="No capabilities completely unavailable."
                    accentClass="text-fg-muted"
                  />
                  <VerificationBucket
                    title={`Verification Failures (${verification.verificationFailures.length})`}
                    items={verification.verificationFailures}
                    emptyText="Zero verification failures."
                    accentClass="text-status-error"
                  />
                </div>
              ) : (
                <div className="p-4 bg-panel-secondary border border-border-subtle text-secondary text-fg-secondary">
                  You may enter the main workspace immediately and run Tool Discovery later from the Tool Manager.
                </div>
              )}

              <p className="text-[12px] text-fg-muted">
                Missing optional tools never block Antibits startup. Discovery results are cached locally in SQLite so future launches start quickly without rescanning.
              </p>
            </div>
          )}
        </div>
      </div>

      {/* Footer Navigation */}
      <div className="h-14 px-6 border-t border-border-subtle bg-sidebar flex items-center justify-between shrink-0">
        <div>
          {wizardStep > 1 && (
            <button
              type="button"
              disabled={scanning}
              onClick={() => setWizardStep((wizardStep - 1) as 1 | 2 | 3 | 4 | 5)}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover disabled:opacity-40"
            >
              <ArrowLeft className="h-3.5 w-3.5" />
              Back
            </button>
          )}
        </div>

        <div className="flex items-center gap-2">
          {wizardStep === 2 && (
            <button
              type="button"
              disabled={scanning || !profile}
              onClick={() => void handleProceedToTools()}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
            >
              <span>Discover Tools</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          )}

          {wizardStep === 3 && (
            <button
              type="button"
              disabled={scanning}
              onClick={() => void handleProceedToSetupOptions()}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
            >
              <span>Continue to Setup Options</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          )}

          {wizardStep === 4 && (
            <button
              type="button"
              onClick={handleProceedToVerification}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
            >
              <span>Verify Environment</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          )}

          {wizardStep === 5 && (
            <button
              type="button"
              onClick={async () => {
                await completeOnboarding();
                openTab("tool-manager");
              }}
              className="inline-flex items-center gap-2 px-5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
            >
              <Wrench className="h-3.5 w-3.5" />
              <span>Enter Antibits Workspace</span>
            </button>
          )}
        </div>
      </div>
    </div>
  );
}

function VerificationBucket({
  title,
  items,
  emptyText,
  accentClass,
}: {
  title: string;
  items: string[];
  emptyText: string;
  accentClass: string;
}) {
  return (
    <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1.5">
      <div className={`font-medium ${accentClass}`}>{title}</div>
      {items.length === 0 ? (
        <div className="text-[12px] text-fg-muted">{emptyText}</div>
      ) : (
        <ul className="space-y-0.5 text-[12px] text-fg-primary max-h-28 overflow-y-auto">
          {items.map((item, i) => (
            <li key={i} className="truncate">
              • {item}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
