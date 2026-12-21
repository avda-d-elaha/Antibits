import { useMemo, useState } from "react";
import {
  CheckCircle2,
  Cpu,
  Download,
  FileText,
  FolderSearch,
  Layers,
  RefreshCw,
  Search,
  ShieldCheck,
  Sliders,
  Sparkles,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useDependencyStore } from "@/stores/dependencyStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { ParticleWaveform } from "@/components/feedback/ParticleWaveform";
import { ToolDiagnosticModal } from "@/features/tool-manager/ToolDiagnosticModal";
import { DependencyManagerPanel } from "@/features/tool-manager/DependencyManagerPanel";
import { RepairWorkflowModal } from "@/features/tool-manager/RepairWorkflowModal";
import { OneClickFixModal } from "@/features/tool-manager/OneClickFixModal";
import {
  capabilityBadge,
  formatEnvironmentLabel,
  formatStorageBytes,
  healthBadge,
  installBadge,
  integrationBadge,
} from "@/features/tool-manager/toolFormatters";
import type { ToolCategoryKey, ToolEnvironmentKey } from "@/types/discovery";

const CATEGORY_TABS: { id: "all" | ToolCategoryKey; label: string }[] = [
  { id: "all", label: "All" },
  { id: "core_infrastructure", label: "Core Infrastructure" },
  { id: "analysis", label: "Analysis" },
  { id: "development", label: "Development" },
  { id: "compilation", label: "Compilation" },
  { id: "diagnostics", label: "Diagnostics" },
  { id: "testing", label: "Testing" },
  { id: "virtualization", label: "Virtualization" },
  { id: "ai_models", label: "AI Models" },
  { id: "runtime_dependencies", label: "Runtime Dependencies" },
  { id: "utilities", label: "Utilities" },
];

type ManagerSubView = "registry" | "capabilities" | "dependencies" | "system";

export function ToolManagerView() {
  const bundle = useDiscoveryStore((s) => s.bundle);
  const scanning = useDiscoveryStore((s) => s.scanning);
  const verifyingToolId = useDiscoveryStore((s) => s.verifyingToolId);
  const progress = useDiscoveryStore((s) => s.progress);
  const error = useDiscoveryStore((s) => s.error);
  const clearError = useDiscoveryStore((s) => s.clearError);
  const selectedCategory = useDiscoveryStore((s) => s.selectedCategory);
  const setSelectedCategory = useDiscoveryStore((s) => s.setSelectedCategory);
  const selectedToolId = useDiscoveryStore((s) => s.selectedToolId);
  const setSelectedToolId = useDiscoveryStore((s) => s.setSelectedToolId);
  const runToolDiscovery = useDiscoveryStore((s) => s.runToolDiscovery);
  const cancelDiscovery = useDiscoveryStore((s) => s.cancelDiscovery);
  const verifyTool = useDiscoveryStore((s) => s.verifyTool);
  const locateTool = useDiscoveryStore((s) => s.locateTool);
  const clearToolOverride = useDiscoveryStore((s) => s.clearToolOverride);
  const loadDiagnosticReport = useDiscoveryStore((s) => s.loadDiagnosticReport);
  const reopenWizard = useDiscoveryStore((s) => s.reopenWizard);

  const repairingToolId = useDependencyStore((s) => s.repairingToolId);
  const runRepairWorkflow = useDependencyStore((s) => s.runRepairWorkflow);
  const focusInstallComponent = useDependencyStore((s) => s.focusInstallComponent);
  const fixingToolId = useDependencyStore((s) => s.fixingToolId);
  const fixingAll = useDependencyStore((s) => s.fixingAll);
  const fixToolOneClick = useDependencyStore((s) => s.fixToolOneClick);
  const fixAllToolIssues = useDependencyStore((s) => s.fixAllToolIssues);

  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);

  const [subView, setSubView] = useState<ManagerSubView>("registry");
  const [envFilter, setEnvFilter] = useState<"all" | ToolEnvironmentKey>("all");
  const [query, setQuery] = useState("");
  const [configuring, setConfiguring] = useState(false);
  const [customPathInput, setCustomPathInput] = useState("");

  const filteredTools = useMemo(() => {
    const q = query.trim().toLowerCase();
    return bundle.tools.filter((tool) => {
      if (selectedCategory !== "all" && tool.category !== selectedCategory) return false;
      if (envFilter !== "all" && tool.environment !== envFilter) return false;
      if (
        q &&
        !tool.displayName.toLowerCase().includes(q) &&
        !tool.description.toLowerCase().includes(q) &&
        !tool.id.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [bundle.tools, envFilter, query, selectedCategory]);

  const selectedTool = useMemo(
    () => bundle.tools.find((t) => t.id === selectedToolId) ?? filteredTools[0] ?? null,
    [bundle.tools, filteredTools, selectedToolId]
  );

  const stats = useMemo(() => {
    const installed = bundle.tools.filter((t) => t.installed === "installed").length;
    const working = bundle.tools.filter((t) => t.working === "working").length;
    const integrated = bundle.tools.filter((t) => t.integrated === "integrated").length;
    const missing = bundle.tools.filter((t) => t.installed === "missing").length;
    const fixableIssues = bundle.tools.filter(
      (t) =>
        t.installed === "unscanned" ||
        (t.installed === "installed" &&
          (t.working !== "working" || t.integrated !== "integrated"))
    ).length;
    const readyCaps = bundle.capabilities.filter(
      (c) => c.status === "available" || c.status === "pending_bridge"
    ).length;
    return { installed, working, integrated, missing, fixableIssues, readyCaps };
  }, [bundle.capabilities, bundle.tools]);

  const handleRescan = async () => {
    const ok = await runToolDiscovery();
    void refreshLogs();
    if (ok) {
      pushNotification({
        level: "success",
        title: "Environment & Tool Discovery Updated",
        message: "Cached registry and capability mapping refreshed from host and WSL2.",
      });
    }
  };

  const handleLocateBrowse = async () => {
    if (!selectedTool) return;
    const picked = await ipc.browseFileOrFolder(false);
    if (picked) {
      setCustomPathInput(picked);
      setConfiguring(true);
    }
  };

  const handleSaveOverride = async () => {
    if (!selectedTool) return;
    const ok = await locateTool(selectedTool.id, customPathInput);
    if (ok) {
      setConfiguring(false);
      void refreshLogs();
      pushNotification({
        level: "success",
        title: "Tool Location Saved",
        message: `Updated custom path for ${selectedTool.displayName} and re-verified.`,
      });
    }
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Top Toolbar */}
      <div className="px-6 py-3.5 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2.5">
            <h1 className="text-section font-semibold text-fg-primary">Tool Manager</h1>
            <StatusPill variant={bundle.tools.length > 0 ? "success" : "neutral"}>
              {bundle.tools.length > 0 ? `${bundle.tools.length} Registered` : "Unscanned"}
            </StatusPill>
            {bundle.capturedAt && (
              <span className="font-mono text-[11px] text-fg-muted hidden lg:inline">
                Cached: {new Date(bundle.capturedAt).toLocaleTimeString()}
              </span>
            )}
          </div>
          <p className="text-[12px] text-fg-muted">
            Separates Installed, Working, and Integrated states. Never reinstalls verified tools automatically.
          </p>
        </div>

        <div className="flex items-center gap-2">
          {stats.fixableIssues > 0 && (
            <button
              type="button"
              disabled={fixingAll || Boolean(fixingToolId) || scanning}
              onClick={() => void fixAllToolIssues()}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-status-warning/50 bg-status-warning/15 text-secondary font-medium text-status-warning hover:bg-status-warning/25 transition-colors duration-fast disabled:opacity-40"
            >
              <Zap className="h-3.5 w-3.5" />
              {fixingAll ? "Fixing Issues..." : `Fix All Issues (${stats.fixableIssues})`}
            </button>
          )}
          <button
            type="button"
            onClick={() => void reopenWizard()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover transition-colors duration-fast"
          >
            <Sparkles className="h-3.5 w-3.5 text-accent" />
            Setup Wizard
          </button>
          {scanning ? (
            <button
              type="button"
              onClick={() => void cancelDiscovery()}
              className="px-3 py-1.5 border border-status-error/40 bg-status-error/10 text-secondary text-status-error hover:bg-status-error/20"
            >
              Cancel Scan
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void handleRescan()}
              className="inline-flex items-center gap-1.5 px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 transition-opacity duration-fast"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              Rescan Environment
            </button>
          )}
        </div>
      </div>

      {/* Main Content Scroll */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="max-w-6xl mx-auto space-y-5">
          {error && <ErrorBanner error={error} onDismiss={clearError} />}

          {scanning && (
            <div className="p-3.5 bg-panel-secondary border border-accent/40 flex flex-wrap items-center justify-between gap-2">
              <ParticleWaveform
                active
                label={progress?.label ?? "Running non-destructive environment & tool discovery..."}
              />
              {progress && (
                <span className="font-mono text-[11px] text-fg-secondary">
                  Step {progress.step} / {progress.totalSteps} · {progress.detail}
                </span>
              )}
            </div>
          )}

          {bundle.tools.length === 0 && !scanning ? (
            <div className="border border-border-subtle bg-panel-secondary/50">
              <EmptyState
                icon={<Wrench className="h-4 w-4" />}
                badge="Cached Discovery Empty"
                title="No Environment Scan Cached Yet"
                description="Run a scoped, read-only scan across Windows PATH, REA-Sandbox manifests, WSL2 Ubuntu, and local Ollama to populate the Tool Registry and Capability Map."
                actions={
                  <>
                    <button
                      type="button"
                      onClick={() => void handleRescan()}
                      className="inline-flex items-center gap-1.5 px-4 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      Run Live Tool Discovery
                    </button>
                    <button
                      type="button"
                      onClick={() => void reopenWizard()}
                      className="px-3.5 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
                    >
                      Launch Setup Wizard
                    </button>
                  </>
                }
              />
            </div>
          ) : (
            <>
              {/* KPI Summary Strip + Sub-View Tabs */}
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-1 border border-border-subtle bg-panel-secondary p-0.5">
                  {(
                    [
                      { id: "registry", label: "Components Registry", icon: Wrench },
                      { id: "capabilities", label: "Capability Map", icon: Layers },
                      { id: "dependencies", label: "Dependency Manager", icon: Download },
                      { id: "system", label: "System Profile", icon: Cpu },
                    ] as const
                  ).map(({ id, label, icon: Icon }) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setSubView(id)}
                      className={`inline-flex items-center gap-1.5 px-3 py-1 text-secondary transition-colors duration-fast ${
                        subView === id
                          ? "bg-accent text-white"
                          : "text-fg-secondary hover:text-fg-primary hover:bg-hover"
                      }`}
                    >
                      <Icon className="h-3.5 w-3.5" />
                      {label}
                    </button>
                  ))}
                </div>

                <div className="flex flex-wrap items-center gap-3 font-mono text-[11px]">
                  <span className="text-status-success">Working: {stats.working}</span>
                  <span className="text-accent">Integrated: {stats.integrated}</span>
                  <span className="text-fg-secondary">Installed: {stats.installed}</span>
                  <span className="text-status-warning">Missing: {stats.missing}</span>
                  <span className="text-status-info">
                    Capabilities Ready: {stats.readyCaps}/{bundle.capabilities.length}
                  </span>
                </div>
              </div>

              {/* SUBVIEW 1: COMPONENTS REGISTRY */}
              {subView === "registry" && (
                <div className="space-y-4">
                  {/* Filters */}
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1">
                      {CATEGORY_TABS.map((cat) => (
                        <button
                          key={cat.id}
                          type="button"
                          onClick={() => setSelectedCategory(cat.id)}
                          className={`px-2 py-1 text-[11px] border transition-colors duration-fast ${
                            selectedCategory === cat.id
                              ? "border-accent bg-accent-muted text-fg-primary"
                              : "border-border-subtle bg-panel-secondary text-fg-muted hover:text-fg-secondary"
                          }`}
                        >
                          {cat.label}
                        </button>
                      ))}
                    </div>

                    <div className="flex items-center gap-2">
                      <select
                        aria-label="Filter by environment"
                        value={envFilter}
                        onChange={(e) => setEnvFilter(e.target.value as "all" | ToolEnvironmentKey)}
                        className="h-7 px-2 bg-app border border-border-subtle text-[12px] text-fg-secondary focus:border-accent focus:outline-none"
                      >
                        <option value="all">All Environments</option>
                        <option value="windows_host">Windows Host</option>
                        <option value="wsl_ubuntu">WSL2 Ubuntu</option>
                        <option value="windows_sandbox">Windows Sandbox</option>
                        <option value="host_embedded">Embedded</option>
                      </select>
                      <div className="relative w-48">
                        <Search className="h-3.5 w-3.5 text-fg-muted absolute left-2.5 top-2" />
                        <input
                          type="text"
                          value={query}
                          onChange={(e) => setQuery(e.target.value)}
                          placeholder="Search components..."
                          aria-label="Search tool components"
                          className="w-full h-7 pl-8 pr-2 bg-app border border-border-subtle text-[12px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
                        />
                      </div>
                    </div>
                  </div>

                  {/* Registry Table */}
                  <div className="border border-border-subtle overflow-x-auto">
                    <table className="w-full text-left border-collapse text-secondary">
                      <thead>
                        <tr className="bg-panel-secondary border-b border-border-subtle text-[11px] uppercase tracking-wider text-fg-muted">
                          <th className="py-2 px-2 font-medium">Component</th>
                          <th className="py-2 px-2 font-medium">Env</th>
                          <th className="py-2 px-2 font-medium">1. Installed</th>
                          <th className="py-2 px-2 font-medium">2. Working</th>
                          <th className="py-2 px-2 font-medium">3. Integrated</th>
                          <th className="py-2 px-2 font-medium text-right hidden 2xl:table-cell">Storage</th>
                          <th className="py-2 px-2 font-medium text-right">Quick Fix</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border-subtle">
                        {filteredTools.length === 0 ? (
                          <tr>
                            <td colSpan={7} className="py-8 text-center text-fg-muted">
                              No components match the current category or search filter.
                            </td>
                          </tr>
                        ) : (
                          filteredTools.map((tool) => {
                            const active = selectedTool?.id === tool.id;
                            const inst = installBadge(tool.installed);
                            const hlth = healthBadge(tool.working);
                            const intg = integrationBadge(tool.integrated);
                            return (
                              <tr
                                key={tool.id}
                                onClick={() => {
                                  setSelectedToolId(tool.id);
                                  setConfiguring(false);
                                }}
                                className={`cursor-pointer transition-colors duration-fast ${
                                  active ? "bg-accent-muted/70" : "hover:bg-hover/40"
                                }`}
                              >
                                <td className="py-2 px-2 max-w-[180px]">
                                  <div className="flex items-center gap-1.5">
                                    <button
                                      type="button"
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        setSelectedToolId(tool.id);
                                        setConfiguring(false);
                                      }}
                                      className="font-medium text-fg-primary truncate text-left hover:underline focus:outline-none focus:underline"
                                    >
                                      {tool.displayName}
                                    </button>
                                    {tool.essential && (
                                      <span className="font-mono text-[9px] uppercase px-1 py-0.5 bg-panel-primary border border-border-subtle text-fg-muted shrink-0">
                                        Req
                                      </span>
                                    )}
                                    {tool.customPathOverride && (
                                      <span className="font-mono text-[9px] uppercase px-1 py-0.5 border border-accent/40 text-accent shrink-0">
                                        Custom
                                      </span>
                                    )}
                                  </div>
                                  <div className="text-[11px] text-fg-muted truncate">
                                    {tool.currentVersion ?? tool.description}
                                  </div>
                                </td>
                                <td className="py-2 px-2 font-mono text-[11px] text-fg-secondary whitespace-nowrap">
                                  {formatEnvironmentLabel(tool.environment)}
                                </td>
                                <td className="py-2 px-2 whitespace-nowrap">
                                  <StatusPill variant={inst.variant}>{inst.label}</StatusPill>
                                </td>
                                <td className="py-2 px-2 whitespace-nowrap">
                                  <StatusPill variant={hlth.variant}>{hlth.label}</StatusPill>
                                </td>
                                <td className="py-2 px-2 whitespace-nowrap">
                                  <StatusPill variant={intg.variant}>{intg.label}</StatusPill>
                                </td>
                                <td className="py-2 px-2 font-mono text-[11px] text-fg-muted whitespace-nowrap text-right hidden 2xl:table-cell">
                                  {tool.measuredStorageBytes != null
                                    ? formatStorageBytes(tool.measuredStorageBytes)
                                    : formatStorageBytes(tool.estimatedStorageBytes)}
                                </td>
                                <td
                                  className="py-2 px-2 whitespace-nowrap text-right"
                                  onClick={(e) => e.stopPropagation()}
                                >
                                  {tool.installed === "installed" &&
                                  (tool.working === "degraded" || tool.working === "broken") ? (
                                    <button
                                      type="button"
                                      disabled={fixingToolId === tool.id || fixingAll || scanning}
                                      aria-label={`Fix Health for ${tool.displayName}`}
                                      onClick={() => void fixToolOneClick(tool.id, false)}
                                      className="inline-flex items-center gap-1 px-2 py-0.5 border border-status-warning/50 bg-status-warning/15 text-[11px] font-medium text-status-warning hover:bg-status-warning/25 disabled:opacity-40"
                                    >
                                      <Zap className="h-3 w-3" />
                                      {fixingToolId === tool.id ? "Fixing..." : "Fix Health"}
                                    </button>
                                  ) : tool.installed === "unscanned" ||
                                    (tool.installed === "installed" &&
                                      tool.integrated !== "integrated") ? (
                                    <button
                                      type="button"
                                      disabled={fixingToolId === tool.id || fixingAll || scanning}
                                      aria-label={`Fix Integration for ${tool.displayName}`}
                                      onClick={() => void fixToolOneClick(tool.id, false)}
                                      className="inline-flex items-center gap-1 px-2 py-0.5 border border-accent/60 bg-accent-muted text-[11px] font-medium text-fg-primary hover:bg-accent hover:text-white transition-colors duration-fast disabled:opacity-40"
                                    >
                                      <Zap className="h-3 w-3" />
                                      {fixingToolId === tool.id ? "Fixing..." : "Fix Integration"}
                                    </button>
                                  ) : tool.installed === "missing" ? (
                                    <button
                                      type="button"
                                      disabled={fixingToolId === tool.id || fixingAll || scanning}
                                      aria-label={`Download and Setup ${tool.displayName}`}
                                      onClick={() => void fixToolOneClick(tool.id, false)}
                                      className="inline-flex items-center gap-1 px-2 py-0.5 border border-border-subtle bg-panel-primary text-[11px] text-fg-secondary hover:text-fg-primary hover:border-accent disabled:opacity-40"
                                    >
                                      <Download className="h-3 w-3 text-accent" />
                                      {fixingToolId === tool.id ? "Checking..." : "Setup"}
                                    </button>
                                  ) : (
                                    <span className="inline-flex items-center gap-1 font-mono text-[11px] text-status-success">
                                      <CheckCircle2 className="h-3 w-3" />
                                      Ready
                                    </span>
                                  )}
                                </td>
                              </tr>
                            );
                          })
                        )}
                      </tbody>
                    </table>
                  </div>

                  {/* Selected Tool Details & Actions Panel */}
                  {selectedTool && (
                    <div className="p-4 bg-panel-secondary border border-border-subtle space-y-4">
                      <div className="flex flex-wrap items-start justify-between gap-3 border-b border-border-subtle pb-3">
                        <div className="space-y-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <h2 className="text-section font-semibold text-fg-primary">
                              {selectedTool.displayName}
                            </h2>
                            <span className="font-mono text-[11px] text-fg-muted">
                              {selectedTool.id}
                            </span>
                            <StatusPill variant="neutral">{selectedTool.categoryLabel}</StatusPill>
                          </div>
                          <p className="text-secondary text-fg-secondary">{selectedTool.description}</p>
                        </div>

                        {/* All Section 07 Actions + One-Click Auto-Fix */}
                        <div className="flex flex-wrap items-center gap-1.5">
                          {selectedTool.installed === "installed" &&
                            (selectedTool.working === "degraded" ||
                              selectedTool.working === "broken") && (
                              <button
                                type="button"
                                disabled={
                                  fixingToolId === selectedTool.id || fixingAll || scanning
                                }
                                onClick={() => void fixToolOneClick(selectedTool.id, false)}
                                className="inline-flex items-center gap-1 px-2.5 py-1 border border-status-warning/60 bg-status-warning/20 text-[12px] font-medium text-status-warning hover:bg-status-warning/30 disabled:opacity-40"
                              >
                                <Zap className="h-3.5 w-3.5" />
                                {fixingToolId === selectedTool.id
                                  ? "Fixing Health..."
                                  : "Fix Degraded Health"}
                              </button>
                            )}

                          {(selectedTool.installed === "unscanned" ||
                            (selectedTool.installed === "installed" &&
                              selectedTool.working === "working" &&
                              selectedTool.integrated !== "integrated")) && (
                            <button
                              type="button"
                              disabled={
                                fixingToolId === selectedTool.id || fixingAll || scanning
                              }
                              onClick={() => void fixToolOneClick(selectedTool.id, false)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 bg-accent text-white text-[12px] font-medium hover:opacity-90 disabled:opacity-40"
                            >
                              <Zap className="h-3.5 w-3.5" />
                              {fixingToolId === selectedTool.id
                                ? "Integrating..."
                                : "Fix Integration (1-Click)"}
                            </button>
                          )}

                          {selectedTool.installed === "missing" && (
                            <button
                              type="button"
                              disabled={
                                fixingToolId === selectedTool.id || fixingAll || scanning
                              }
                              onClick={() => void fixToolOneClick(selectedTool.id, false)}
                              className="inline-flex items-center gap-1 px-2.5 py-1 bg-accent text-white text-[12px] font-medium hover:opacity-90 disabled:opacity-40"
                            >
                              <Download className="h-3.5 w-3.5" />
                              {fixingToolId === selectedTool.id
                                ? "Checking Source..."
                                : "Download & Setup"}
                            </button>
                          )}

                          <button
                            type="button"
                            disabled={verifyingToolId === selectedTool.id || scanning}
                            onClick={() => void verifyTool(selectedTool.id)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover disabled:opacity-40"
                          >
                            <CheckCircle2 className="h-3.5 w-3.5 text-status-success" />
                            {verifyingToolId === selectedTool.id ? "Verifying..." : "Verify"}
                          </button>

                          <button
                            type="button"
                            onClick={() => {
                              setCustomPathInput(
                                selectedTool.customPathOverride ?? selectedTool.installationPath ?? ""
                              );
                              setConfiguring((v) => !v);
                            }}
                            className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                          >
                            <FolderSearch className="h-3.5 w-3.5 text-accent" />
                            Locate / Configure
                          </button>

                          <button
                            type="button"
                            disabled={
                              verifyingToolId === selectedTool.id ||
                              repairingToolId === selectedTool.id ||
                              scanning
                            }
                            onClick={() => void runRepairWorkflow(selectedTool.id)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover disabled:opacity-40"
                          >
                            <Sliders className="h-3.5 w-3.5 text-fg-secondary" />
                            {repairingToolId === selectedTool.id ? "Repairing..." : "Repair Integration"}
                          </button>

                          {selectedTool.installed === "missing" && (
                            <button
                              type="button"
                              onClick={() => {
                                setSubView("dependencies");
                                void focusInstallComponent(selectedTool.id);
                              }}
                              title="Open Dependency Manager with live official source preview & explicit approval gate."
                              className="inline-flex items-center gap-1 px-2.5 py-1 border border-accent/60 bg-accent-muted text-[12px] text-fg-primary hover:bg-accent hover:text-white transition-colors duration-fast"
                            >
                              <Download className="h-3.5 w-3.5" />
                              Install Missing Component
                            </button>
                          )}

                          <button
                            type="button"
                            onClick={() => void loadDiagnosticReport(selectedTool.id)}
                            className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                          >
                            <FileText className="h-3.5 w-3.5 text-status-info" />
                            Diagnostic Report
                          </button>
                        </div>
                      </div>

                      {configuring && (
                        <div className="p-3 bg-panel-primary border border-accent/50 space-y-2">
                          <div className="flex items-center justify-between">
                            <span className="text-secondary font-medium text-fg-primary">
                              Locate Custom Installation Path
                            </span>
                            <button
                              type="button"
                              onClick={() => setConfiguring(false)}
                              className="text-fg-muted hover:text-fg-primary"
                            >
                              <X className="h-3.5 w-3.5" />
                            </button>
                          </div>
                          <div className="flex flex-wrap gap-2">
                            <input
                              type="text"
                              value={customPathInput}
                              onChange={(e) => setCustomPathInput(e.target.value)}
                              placeholder="Absolute Windows path or WSL /path..."
                              className="flex-1 min-w-[220px] h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                            />
                            <button
                              type="button"
                              onClick={() => void handleLocateBrowse()}
                              className="px-3 h-8 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
                            >
                              Browse...
                            </button>
                            <button
                              type="button"
                              onClick={() => void handleSaveOverride()}
                              className="px-3 h-8 bg-accent text-white text-secondary hover:opacity-90"
                            >
                              Save & Verify
                            </button>
                            {selectedTool.customPathOverride && (
                              <button
                                type="button"
                                onClick={async () => {
                                  await clearToolOverride(selectedTool.id);
                                  setConfiguring(false);
                                }}
                                className="px-3 h-8 border border-status-warning/40 text-status-warning text-secondary hover:bg-status-warning/10"
                              >
                                Clear Override
                              </button>
                            )}
                          </div>
                        </div>
                      )}

                      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3 text-[12px]">
                        <div>
                          <div className="text-fg-muted text-[11px]">Version / Supported Range</div>
                          <div className="font-mono text-fg-primary">
                            {selectedTool.currentVersion ?? "Not detected"} ({selectedTool.supportedVersionRange})
                          </div>
                        </div>
                        <div>
                          <div className="text-fg-muted text-[11px]">Installation Path</div>
                          <div className="font-mono text-fg-primary break-all">
                            {selectedTool.installationPath ?? "Not located"}
                          </div>
                        </div>
                        <div>
                          <div className="text-fg-muted text-[11px]">Installation Source</div>
                          <div className="text-fg-primary">{selectedTool.installationSource}</div>
                        </div>
                        <div>
                          <div className="text-fg-muted text-[11px]">Dependencies</div>
                          <div className="font-mono text-fg-secondary">
                            {selectedTool.dependencies.length > 0
                              ? selectedTool.dependencies.join(", ")
                              : "None"}
                          </div>
                        </div>
                        <div>
                          <div className="text-fg-muted text-[11px]">Capabilities Enabled</div>
                          <div className="font-mono text-fg-secondary">
                            {selectedTool.requiredCapabilities.join(", ") || "None"}
                          </div>
                        </div>
                        <div>
                          <div className="text-fg-muted text-[11px]">Integration Note</div>
                          <div className="text-fg-secondary">{selectedTool.integrationNote}</div>
                        </div>
                      </div>

                      {selectedTool.failureInfo && (
                        <div className="p-2.5 border border-status-error/40 bg-panel-primary font-mono text-[11px] text-status-error">
                          Failure: {selectedTool.failureInfo}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}

              {/* SUBVIEW 2: CAPABILITY MAP */}
              {subView === "capabilities" && (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                  {bundle.capabilities.map((cap) => {
                    const badge = capabilityBadge(cap.status);
                    return (
                      <div
                        key={cap.id}
                        className="p-4 bg-panel-secondary border border-border-subtle space-y-2"
                      >
                        <div className="flex items-start justify-between gap-2">
                          <div className="font-medium text-fg-primary">{cap.name}</div>
                          <StatusPill variant={badge.variant}>{badge.label}</StatusPill>
                        </div>
                        <p className="text-secondary text-fg-secondary">{cap.description}</p>
                        <div className="font-mono text-[11px] text-fg-muted">
                          Required tools: {cap.requiredToolIds.join(", ")}
                        </div>
                        {cap.missingToolIds.length > 0 && (
                          <div className="font-mono text-[11px] text-status-warning">
                            Missing / Degraded: {cap.missingToolIds.join(", ")}
                          </div>
                        )}
                        {cap.phaseNote && (
                          <div className="text-[11px] text-fg-muted border-t border-border-subtle pt-1.5">
                            {cap.phaseNote}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}

              {/* SUBVIEW 3: DEPENDENCY MANAGER (Phase 7) */}
              {subView === "dependencies" && <DependencyManagerPanel />}

              {/* SUBVIEW 4: SYSTEM PROFILE */}
              {subView === "system" && bundle.systemProfile && (
                <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-secondary">
                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="font-medium text-fg-primary">Host Hardware & OS</div>
                    <div className="grid grid-cols-[120px_1fr] gap-y-1 font-mono text-[12px]">
                      <span className="text-fg-muted">OS</span>
                      <span>
                        {bundle.systemProfile.osName} ({bundle.systemProfile.osVersion})
                      </span>
                      <span className="text-fg-muted">CPU</span>
                      <span>{bundle.systemProfile.cpuBrand}</span>
                      <span className="text-fg-muted">Cores / Threads</span>
                      <span>
                        {bundle.systemProfile.cpuPhysicalCores} / {bundle.systemProfile.cpuLogicalThreads}
                      </span>
                      <span className="text-fg-muted">Memory</span>
                      <span>
                        {(bundle.systemProfile.availableMemoryMb / 1024).toFixed(1)} GB free /{" "}
                        {(bundle.systemProfile.totalMemoryMb / 1024).toFixed(1)} GB total
                      </span>
                    </div>
                  </div>

                  <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
                    <div className="font-medium text-fg-primary">REA Autopilot & Ollama Detection</div>
                    <div className="grid grid-cols-[120px_1fr] gap-y-1 font-mono text-[12px]">
                      <span className="text-fg-muted">REA Controller</span>
                      <span className="break-all">
                        {bundle.systemProfile.reaInstallation.controllerPath ?? "Not detected"}
                      </span>
                      <span className="text-fg-muted">REA Engine</span>
                      <span className="break-all">
                        {bundle.systemProfile.reaInstallation.enginePath ?? "Not detected"}
                      </span>
                      <span className="text-fg-muted">REA Sandbox</span>
                      <span className="break-all">
                        {bundle.systemProfile.reaInstallation.sandboxDir ?? "Not detected"}
                      </span>
                      <span className="text-fg-muted">Ollama AI</span>
                      <span>
                        {bundle.systemProfile.ollamaReachable
                          ? `${bundle.systemProfile.ollamaModels.length} local model(s) on ${bundle.systemProfile.ollamaEndpoint}`
                          : "Offline"}
                      </span>
                    </div>
                  </div>
                </div>
              )}

              <div className="flex items-center gap-2 text-[11px] text-fg-muted pt-1">
                <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
                <span>
                  Read-only discovery verified. Existing REA Autopilot installations are never altered, reinstalled, or downgraded automatically.
                </span>
              </div>
            </>
          )}
        </div>
      </div>

      <ToolDiagnosticModal />
      <RepairWorkflowModal />
      <OneClickFixModal />
    </div>
  );
}
