import { useEffect, useState } from "react";
import {
  Activity,
  BookmarkPlus,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  FileText,
  Lock,
  Play,
  Plug,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Square,
  Trash2,
  XCircle,
} from "lucide-react";
import { useEngineStore } from "@/stores/engineStore";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useJobStore } from "@/stores/jobStore";
import { StatusPill } from "@/components/common/StatusPill";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import type { OperationSelectionMode } from "@/types/engine";

export function ExecutionPlanView() {
  const health = useEngineStore((s) => s.health);
  const capabilities = useEngineStore((s) => s.capabilities);
  const checkingHealth = useEngineStore((s) => s.checkingHealth);
  const error = useEngineStore((s) => s.error);
  const clearError = useEngineStore((s) => s.clearError);
  const checkHealth = useEngineStore((s) => s.checkHealth);

  const presets = useEngineStore((s) => s.presets);
  const selectedMode = useEngineStore((s) => s.selectedMode);
  const setSelectedMode = useEngineStore((s) => s.setSelectedMode);
  const customOperationIds = useEngineStore((s) => s.customOperationIds);
  const toggleCustomOperation = useEngineStore((s) => s.toggleCustomOperation);
  const selectedPresetId = useEngineStore((s) => s.selectedPresetId);
  const setSelectedPresetId = useEngineStore((s) => s.setSelectedPresetId);
  const savePreset = useEngineStore((s) => s.savePreset);
  const deletePreset = useEngineStore((s) => s.deletePreset);
  const selectedTargetPath = useEngineStore((s) => s.selectedTargetPath);
  const setSelectedTarget = useEngineStore((s) => s.setSelectedTarget);
  const attachToProject = useEngineStore((s) => s.attachToProject);
  const setAttachToProject = useEngineStore((s) => s.setAttachToProject);

  const plan = useEngineStore((s) => s.plan);
  const rebuildPlan = useEngineStore((s) => s.rebuildPlan);
  const running = useEngineStore((s) => s.running);
  const liveEvents = useEngineStore((s) => s.liveEvents);
  const latestRun = useEngineStore((s) => s.latestRun);
  const executeCurrentPlan = useEngineStore((s) => s.executeCurrentPlan);
  const cancelActiveRun = useEngineStore((s) => s.cancelActiveRun);
  const openArtifact = useEngineStore((s) => s.openArtifact);

  const activeProject = useProjectStore((s) => s.activeProject);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const submitPipelineJob = useJobStore((s) => s.submitPipelineJob);
  const submittingJob = useJobStore((s) => s.submitting);

  const handleSubmitPipelineJob = async () => {
    if (!plan || !plan.canExecuteNow || plan.selectedOperations.length === 0) return;
    await submitPipelineJob({
      title: plan.presetName
        ? `${plan.presetName}${plan.targetPath ? ` — ${plan.targetPath.split("\\").pop()}` : ""}`
        : null,
      operationIds: plan.selectedOperations.map((s) => s.operationId),
      mode: plan.mode,
      presetName: plan.presetName,
      projectId: plan.projectId,
      projectName: plan.projectName,
      manifestPath: activeProject?.manifestPath ?? null,
      targetPath: plan.targetPath,
      targetInputKind: plan.targetInputKind,
      attachToProjectManifest: Boolean(activeProject && attachToProject),
      preApproved: false,
    });
  };

  const [showDiagnostics, setShowDiagnostics] = useState(false);
  const [presetFormOpen, setPresetFormOpen] = useState(false);
  const [presetName, setPresetName] = useState("");
  const [presetDesc, setPresetDesc] = useState("");
  const [expandedSteps, setExpandedSteps] = useState<Record<string, boolean>>({});
  const [manualPathInput, setManualPathInput] = useState("");

  useEffect(() => {
    void rebuildPlan();
  }, [activeProject?.manifest.projectId, activeProject?.manifest.inputs.length, rebuildPlan]);

  const connected = health?.status.state === "connected_read_only";
  const projectInputs = activeProject?.manifest.inputs ?? [];

  const handleSavePreset = async () => {
    if (!presetName.trim()) return;
    const ops =
      selectedMode === "custom"
        ? customOperationIds
        : plan?.selectedOperations.map((s) => s.operationId) ?? [];
    const ok = await savePreset(presetName, presetDesc, ops);
    if (ok) {
      setPresetName("");
      setPresetDesc("");
      setPresetFormOpen(false);
    }
  };

  const applyManualTarget = () => {
    const cleaned = manualPathInput.trim();
    if (!cleaned) {
      setSelectedTarget("", null);
      return;
    }
    const lower = cleaned.toLowerCase();
    const kind = lower.endsWith(".dll")
      ? "library_dll"
      : lower.endsWith(".exe")
        ? "executable_pe"
        : !cleaned.split(/[\\/]/).pop()?.includes(".")
          ? "application_directory"
          : "other_file";
    setSelectedTarget(cleaned, kind);
  };

  const toggleStepJson = (key: string) => {
    setExpandedSteps((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  return (
    <div className="h-full overflow-y-auto p-5">
      <div className="max-w-5xl mx-auto space-y-4">
        {/* Header & Live Engine Connection Strip */}
        <div className="border border-border-subtle bg-panel-secondary p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1">
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-page font-semibold text-fg-primary">
                  Engine Operations &amp; Execution Plan
                </h1>
                {connected ? (
                  <StatusPill variant="success">Connected (Read-Only)</StatusPill>
                ) : (
                  <StatusPill variant="warning">
                    {health?.offlineForcedBySetting ? "Offline-Only Mode" : "Engine Offline"}
                  </StatusPill>
                )}
                {health && (
                  <span className="font-mono text-[11px] text-fg-muted">
                    {health.correlationId} · {health.latencyMs} ms
                  </span>
                )}
              </div>
              <p className="text-secondary text-fg-secondary">
                {health?.status.summary ??
                  "Verify live read-only WSL2 REA Autopilot connectivity to plan and execute supported inspection workflows without modifying REA."}
              </p>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={() => setShowDiagnostics((v) => !v)}
                className="px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover"
              >
                {showDiagnostics ? "Hide Bridge Details" : "Bridge Details"}
              </button>
              <button
                type="button"
                onClick={() => void checkHealth()}
                disabled={checkingHealth || running}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-50"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${checkingHealth ? "animate-spin" : ""}`} />
                {checkingHealth
                  ? "Checking Health..."
                  : connected
                    ? "Refresh Health"
                    : "Check Engine Health"}
              </button>
            </div>
          </div>

          {showDiagnostics && health && (
            <div className="pt-3 border-t border-border-subtle grid grid-cols-1 md:grid-cols-2 gap-3 text-[12px]">
              <div className="p-3 bg-panel-primary border border-border-subtle space-y-1.5">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                  Verified Engine Endpoints (Unmodified REA)
                </div>
                <div className="font-mono text-[11px] space-y-1">
                  <div>
                    <span className="text-fg-muted">WSL Distro: </span>
                    <span className="text-fg-primary">{health.wslDistro}</span>
                  </div>
                  <div className="break-all">
                    <span className="text-fg-muted">Controller: </span>
                    <span className="text-fg-primary">{health.resolvedControllerPath}</span>
                  </div>
                  <div className="break-all">
                    <span className="text-fg-muted">V2 Engine: </span>
                    <span className="text-fg-primary">
                      {health.resolvedEnginePath ?? "Not resolved"}
                    </span>
                  </div>
                  {health.controller && (
                    <div>
                      <span className="text-fg-muted">Controller Policy: </span>
                      <span className="text-status-success">
                        mode={health.controller.mode}, execution_allowed=
                        {String(health.controller.executionAllowed)}, binary_exec=
                        {String(health.controller.binaryExecutionEnabled)}
                      </span>
                    </div>
                  )}
                </div>
              </div>

              <div className="p-3 bg-panel-primary border border-border-subtle space-y-1.5">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                  V2 Adapters &amp; Privilege Boundaries
                </div>
                {health.adapters.length > 0 && (
                  <div className="flex flex-wrap gap-1.5">
                    {health.adapters.map((a) => (
                      <span
                        key={a.id}
                        className={`px-1.5 py-0.5 font-mono text-[10px] border ${
                          a.available
                            ? "border-status-success/40 text-status-success bg-status-success/10"
                            : "border-border-subtle text-fg-muted"
                        }`}
                      >
                        {a.tool} {a.version ? `(${a.version})` : ""}
                      </span>
                    ))}
                  </div>
                )}
                {health.privilegeBoundaryNotes.map((note, i) => (
                  <p key={i} className="text-[11px] text-fg-muted leading-snug">
                    • {note}
                  </p>
                ))}
              </div>
            </div>
          )}
        </div>

        {error && <ErrorBanner error={error} onDismiss={clearError} />}

        {/* Target Selection + Mode Selector (clean responsive stack with zero clipping) */}
        <div className="space-y-4">
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {/* Target Selection */}
            <div className="border border-border-subtle bg-panel-secondary p-3.5 space-y-2.5 min-w-0">
              <div className="flex items-center justify-between">
                <span className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
                  Target Input (Read-Only)
                </span>
                {activeProject && (
                  <span className="font-mono text-[11px] text-accent">
                    Project: {activeProject.manifest.projectName}
                  </span>
                )}
              </div>

              {projectInputs.length > 0 && (
                <div className="space-y-1">
                  <label
                    htmlFor="engine-project-input-select"
                    className="text-[11px] text-fg-muted block"
                  >
                    Active Project Input
                  </label>
                  <select
                    id="engine-project-input-select"
                    value={selectedTargetPath || projectInputs[0]?.normalizedPath || ""}
                    onChange={(e) => {
                      const val = e.target.value;
                      if (val === "__none__") {
                        setSelectedTarget("", null);
                      } else {
                        const found = projectInputs.find((i) => i.normalizedPath === val);
                        setSelectedTarget(val, found?.inputKind ?? null);
                      }
                    }}
                    className="w-full h-8 px-2 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                  >
                    {projectInputs.map((inp) => (
                      <option key={inp.id} value={inp.normalizedPath}>
                        {inp.fileName} ({inp.inputKind})
                      </option>
                    ))}
                    <option value="__none__">No Target (Engine Environment Audit Only)</option>
                  </select>
                </div>
              )}

              <div className="space-y-1">
                <label
                  htmlFor="engine-manual-target"
                  className="text-[11px] text-fg-muted block"
                >
                  Or Specify Local Windows Target Path
                </label>
                <div className="flex gap-1.5">
                  <input
                    id="engine-manual-target"
                    type="text"
                    value={manualPathInput}
                    onChange={(e) => setManualPathInput(e.target.value)}
                    placeholder="e.g. C:\Workspace\Input\sample.dll"
                    className="flex-1 h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
                  />
                  <button
                    type="button"
                    onClick={applyManualTarget}
                    className="px-2.5 h-8 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
                  >
                    Use Path
                  </button>
                </div>
              </div>

              {plan?.targetPath && (
                <div className="p-2 bg-panel-primary border border-border-subtle font-mono text-[11px] space-y-0.5">
                  <div className="text-fg-muted">
                    Windows: <span className="text-fg-primary break-all">{plan.targetPath}</span>
                  </div>
                  <div className="text-fg-muted">
                    WSL2 Mount:{" "}
                    <span className="text-status-info break-all">
                      {plan.targetWslPath ?? "Invalid path"}
                    </span>
                  </div>
                </div>
              )}
            </div>

            {/* Mode Selector & Operation Picker */}
            <div className="border border-border-subtle bg-panel-secondary p-3.5 space-y-3 min-w-0">
              <div className="space-y-2">
                <span className="text-[11px] uppercase tracking-wider text-fg-muted font-medium block">
                  Operation Selection Mode
                </span>
                <div className="grid grid-cols-3 border border-border-subtle bg-panel-primary">
                  {(["recommended", "custom", "preset"] as OperationSelectionMode[]).map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setSelectedMode(m)}
                      className={`px-2 py-1.5 text-[11px] uppercase tracking-wider text-center transition-colors duration-fast ${
                        selectedMode === m
                          ? "bg-accent text-white"
                          : "text-fg-secondary hover:text-fg-primary hover:bg-hover"
                      }`}
                    >
                      {m}
                    </button>
                  ))}
                </div>
              </div>

              {selectedMode === "recommended" && (
                <p className="text-[12px] text-fg-secondary leading-relaxed">
                  Automatically selects verified read-only REA operations matching the active
                  project input type ({plan?.targetInputKind ?? "environment audit"}) and live engine
                  capabilities.
                </p>
              )}

              {selectedMode === "custom" && (
                <div className="space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] text-fg-muted">
                      Select individual capabilities (gated Phase 5 ops shown honestly):
                    </span>
                    <button
                      type="button"
                      onClick={() => setPresetFormOpen((v) => !v)}
                      className="inline-flex items-center gap-1 text-[11px] text-accent hover:underline"
                    >
                      <BookmarkPlus className="h-3 w-3" />
                      Save Preset
                    </button>
                  </div>

                  {presetFormOpen && (
                    <div className="p-2.5 bg-panel-primary border border-accent/40 space-y-2">
                      <input
                        type="text"
                        aria-label="New Preset Name"
                        value={presetName}
                        onChange={(e) => setPresetName(e.target.value)}
                        placeholder="Preset name (e.g. Fast PE Triage)"
                        className="w-full h-7 px-2 bg-app border border-border-subtle text-[12px] text-fg-primary"
                      />
                      <input
                        type="text"
                        aria-label="New Preset Description"
                        value={presetDesc}
                        onChange={(e) => setPresetDesc(e.target.value)}
                        placeholder="Optional description"
                        className="w-full h-7 px-2 bg-app border border-border-subtle text-[12px] text-fg-primary"
                      />
                      <div className="flex justify-end gap-1.5">
                        <button
                          type="button"
                          onClick={() => setPresetFormOpen(false)}
                          className="px-2 py-1 text-[11px] border border-border-subtle text-fg-secondary"
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleSavePreset()}
                          className="px-2.5 py-1 text-[11px] bg-accent text-white"
                        >
                          Confirm Save Preset
                        </button>
                      </div>
                    </div>
                  )}

                  <div className="space-y-1.5 max-h-72 overflow-y-auto pr-1">
                    {capabilities.map((cap) => {
                      const checked = customOperationIds.includes(cap.id);
                      const gated = !cap.supportedInPhase4;
                      return (
                        <label
                          key={cap.id}
                          className={`flex items-start gap-2 p-2 border text-[12px] ${
                            gated
                              ? "border-border-subtle bg-app/50 opacity-70 cursor-not-allowed"
                              : checked
                                ? "border-accent/60 bg-accent-muted cursor-pointer"
                                : "border-border-subtle bg-panel-primary hover:bg-hover cursor-pointer"
                          }`}
                        >
                          <input
                            type="checkbox"
                            disabled={gated}
                            checked={!gated && checked}
                            onChange={() => !gated && toggleCustomOperation(cap.id)}
                            className="mt-0.5 accent-[var(--accent)]"
                          />
                          <div className="min-w-0 flex-1 space-y-0.5">
                            <div className="flex flex-wrap items-center justify-between gap-1">
                              <span className="font-medium text-fg-primary">{cap.name}</span>
                              {gated ? (
                                <span className="inline-flex items-center gap-1 px-1.5 py-0.5 text-[10px] font-mono border border-border-subtle text-fg-muted">
                                  <Lock className="h-2.5 w-2.5" />
                                  Phase 5 Gated
                                </span>
                              ) : (
                                <span className="px-1.5 py-0.5 text-[10px] font-mono border border-status-info/40 text-status-info">
                                  Read-Only
                                </span>
                              )}
                            </div>
                            <div className="text-[11px] text-fg-muted">{cap.category}</div>
                            {gated && cap.unavailableReason && (
                              <div className="text-[11px] text-status-warning">
                                {cap.unavailableReason}
                              </div>
                            )}
                          </div>
                        </label>
                      );
                    })}
                  </div>
                </div>
              )}

              {selectedMode === "preset" && (
                <div className="space-y-2">
                  <div className="text-[11px] text-fg-muted">
                    Reuse saved operation configurations (built-in + custom SQLite presets):
                  </div>
                  <div className="space-y-1.5">
                    {presets.map((p) => {
                      const active = selectedPresetId === p.id;
                      return (
                        <div
                          key={p.id}
                          className={`p-2.5 border flex items-start justify-between gap-2 ${
                            active
                              ? "border-accent bg-accent-muted"
                              : "border-border-subtle bg-panel-primary hover:bg-hover"
                          }`}
                        >
                          <button
                            type="button"
                            onClick={() => setSelectedPresetId(p.id)}
                            className="text-left flex-1 min-w-0 space-y-0.5"
                          >
                            <div className="flex items-center gap-1.5">
                              <span className="text-[12px] font-medium text-fg-primary">
                                {p.name}
                              </span>
                              <span className="text-[10px] font-mono text-fg-muted">
                                ({p.operationIds.length} ops)
                              </span>
                              {p.builtIn && (
                                <span className="px-1 text-[10px] border border-border-subtle text-fg-muted">
                                  Built-in
                                </span>
                              )}
                            </div>
                            <div className="text-[11px] text-fg-muted">{p.description}</div>
                          </button>
                          {!p.builtIn && (
                            <button
                              type="button"
                              aria-label={`Delete preset ${p.name}`}
                              onClick={() => void deletePreset(p.id)}
                              className="p-1 text-fg-muted hover:text-status-error"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}
            </div>
          </div>

          {/* Pre-Execution Transparency Review & Live Results (Full Center Width) */}
          <div className="space-y-4">
            <div className="border border-border-subtle bg-panel-secondary p-4 space-y-3.5">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2.5">
                <div>
                  <div className="text-section font-semibold text-fg-primary">
                    Pre-Execution Plan Review
                  </div>
                  <div className="font-mono text-[11px] text-fg-muted">
                    {plan ? `${plan.planId} · Mode: ${plan.mode.toUpperCase()}` : "Preparing plan..."}
                    {plan?.presetName ? ` (${plan.presetName})` : ""}
                  </div>
                </div>
                {plan?.canExecuteNow ? (
                  <StatusPill variant="success">Ready (Read-Only)</StatusPill>
                ) : (
                  <StatusPill variant="warning">Blocked / Review Required</StatusPill>
                )}
              </div>

              {plan && (
                <>
                  {/* Planned Operations */}
                  <div className="space-y-1.5">
                    <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                      Planned Operations ({plan.selectedOperations.length})
                    </div>
                    {plan.selectedOperations.length === 0 ? (
                      <div className="p-2.5 bg-panel-primary border border-border-subtle text-[12px] text-fg-muted">
                        No runnable read-only operations match the current mode and target.
                      </div>
                    ) : (
                      <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary">
                        {plan.selectedOperations.map((step, i) => (
                          <div key={step.operationId} className="p-2.5 text-[12px] space-y-0.5">
                            <div className="flex items-center justify-between gap-2">
                              <span className="font-medium text-fg-primary">
                                {i + 1}. {step.name}
                              </span>
                              <span className="font-mono text-[10px] text-fg-muted">
                                {step.category}
                              </span>
                            </div>
                            <div className="font-mono text-[11px] text-status-info">
                              {step.reaSubcommand}
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>

                  {/* Rejected Operations (Honest Gating) */}
                  {plan.rejectedOperations.length > 0 && (
                    <div className="p-2.5 bg-panel-primary border border-status-warning/40 space-y-1 text-[12px]">
                      <div className="text-[11px] uppercase tracking-wider text-status-warning font-medium">
                        Excluded / Unavailable Operations ({plan.rejectedOperations.length})
                      </div>
                      {plan.rejectedOperations.map((rej) => (
                        <div key={rej.operationId} className="text-fg-secondary">
                          • <span className="text-fg-primary">{rej.name}:</span> {rej.reason}
                        </div>
                      ))}
                    </div>
                  )}

                  {/* Section 12 Matrix: Tools, Outputs, Permissions, Isolation */}
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5 text-[12px]">
                    <div className="p-2.5 bg-panel-primary border border-border-subtle space-y-1">
                      <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                        Tools &amp; Dependencies
                      </div>
                      <div className="text-fg-secondary">
                        <span className="text-fg-muted">Available: </span>
                        {plan.availableTools.length > 0
                          ? plan.availableTools.join(", ")
                          : "None verified online"}
                      </div>
                      {plan.missingDependencies.length > 0 && (
                        <div className="text-status-warning">
                          Missing / Offline: {plan.missingDependencies.join(", ")}
                        </div>
                      )}
                      {plan.executionDependencies.length > 0 && (
                        <div className="text-[11px] font-mono text-fg-muted">
                          Step Deps: {plan.executionDependencies.join(" -> ")}
                        </div>
                      )}
                    </div>

                    <div className="p-2.5 bg-panel-primary border border-border-subtle space-y-1">
                      <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                        Isolation &amp; Permissions
                      </div>
                      {plan.isolationRequirements.map((iso, i) => (
                        <div key={i} className="text-fg-secondary">
                          • {iso}
                        </div>
                      ))}
                      {plan.requiredPermissions.map((perm, i) => (
                        <div key={i} className="text-[11px] text-fg-muted">
                          Permission: {perm}
                        </div>
                      ))}
                    </div>
                  </div>

                  <div className="p-2.5 bg-panel-primary border border-border-subtle text-[12px] space-y-1">
                    <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                      Expected Outputs &amp; Resource Estimate
                    </div>
                    <div className="text-fg-secondary">
                      {plan.expectedOutputs.join(" · ") || "Structured JSON inspection output"}
                    </div>
                    <div className="text-[11px] text-fg-muted">{plan.estimatedResourceUsage}</div>
                  </div>

                  {/* Blocking Reasons */}
                  {plan.blockingReasons.length > 0 && (
                    <div className="p-2.5 border border-status-warning/50 bg-status-warning/10 text-[12px] text-status-warning space-y-1">
                      {plan.blockingReasons.map((reason, i) => (
                        <div key={i} className="flex items-start gap-1.5">
                          <ShieldAlert className="h-3.5 w-3.5 shrink-0 mt-0.5" />
                          <span>{reason}</span>
                        </div>
                      ))}
                    </div>
                  )}

                  {/* Execute Bar */}
                  <div className="pt-2 border-t border-border-subtle flex flex-wrap items-center justify-between gap-3">
                    <label className="inline-flex items-center gap-2 text-[12px] text-fg-secondary">
                      <input
                        type="checkbox"
                        checked={attachToProject}
                        disabled={!activeProject}
                        onChange={(e) => setAttachToProject(e.target.checked)}
                        className="accent-[var(--accent)]"
                      />
                      <span>
                        {activeProject
                          ? `Attach JSON report to '${activeProject.manifest.projectName}' (.antibits)`
                          : "Open an .antibits project to also attach reports to its manifest"}
                      </span>
                    </label>

                    <div className="flex flex-wrap items-center gap-2">
                      {running && (
                        <button
                          type="button"
                          onClick={() => void cancelActiveRun()}
                          className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-status-error/60 bg-status-error/10 text-status-error text-secondary hover:bg-status-error/20"
                        >
                          <Square className="h-3.5 w-3.5" />
                          Cancel
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={!plan.canExecuteNow || running || submittingJob}
                        onClick={() => void handleSubmitPipelineJob()}
                        className="inline-flex items-center gap-1.5 px-3.5 py-1.5 border border-accent bg-accent-muted text-fg-primary text-secondary font-medium hover:bg-accent hover:text-white disabled:opacity-40 disabled:cursor-not-allowed transition-colors duration-fast"
                      >
                        <Activity className="h-3.5 w-3.5" />
                        {submittingJob ? "Submitting..." : "Submit to Job Pipeline"}
                      </button>
                      <button
                        type="button"
                        disabled={!plan.canExecuteNow || running}
                        onClick={() => void executeCurrentPlan()}
                        className="inline-flex items-center gap-1.5 px-4 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40 disabled:cursor-not-allowed"
                      >
                        {running ? (
                          <>
                            <Activity className="h-3.5 w-3.5 animate-pulse" />
                            Executing Read-Only...
                          </>
                        ) : (
                          <>
                            <Play className="h-3.5 w-3.5" />
                            Run Read-Only Operations
                          </>
                        )}
                      </button>
                    </div>
                  </div>
                </>
              )}
            </div>

            {/* Live Ordered Events & Latest Run Results */}
            {(running || liveEvents.length > 0 || latestRun) && (
              <div className="border border-border-subtle bg-panel-secondary p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <ShieldCheck className="h-4 w-4 text-accent" />
                    <h2 className="text-section font-semibold text-fg-primary">
                      {running
                        ? "Live Execution Activity"
                        : latestRun
                          ? `Run Results — ${latestRun.runId}`
                          : "Execution Events"}
                    </h2>
                    {latestRun && !running && (
                      <StatusPill
                        variant={
                          latestRun.status === "completed"
                            ? "success"
                            : latestRun.status === "cancelled"
                              ? "warning"
                              : "error"
                        }
                      >
                        {latestRun.status}
                      </StatusPill>
                    )}
                  </div>
                  {latestRun && !running && (
                    <button
                      type="button"
                      onClick={() => {
                        openTab("reports");
                        void openArtifact(`run::${latestRun.runId}`);
                      }}
                      className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                    >
                      <FileText className="h-3.5 w-3.5 text-accent" />
                      Open Full Report
                    </button>
                  )}
                </div>

                {liveEvents.length > 0 && (
                  <div className="p-2.5 bg-app border border-border-subtle font-mono text-[11px] max-h-36 overflow-y-auto space-y-1">
                    {liveEvents.map((ev) => (
                      <div key={ev.eventId} className="flex items-start gap-2">
                        <span className="text-fg-muted shrink-0">#{ev.seq}</span>
                        <span className="text-accent shrink-0">[{ev.status}]</span>
                        <span className="text-fg-secondary">{ev.message}</span>
                      </div>
                    ))}
                  </div>
                )}

                {latestRun && !running && (
                  <div className="space-y-2">
                    <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-fg-secondary">
                      <span>{latestRun.summary}</span>
                      <span className="font-mono text-[11px] text-fg-muted">
                        Correlation: {latestRun.correlationId} · {latestRun.durationMs} ms
                      </span>
                    </div>

                    {latestRun.savedReportPath && (
                      <div className="p-2 bg-panel-primary border border-status-success/40 font-mono text-[11px] text-status-success break-all">
                        Attached to project manifest: {latestRun.savedReportPath}
                      </div>
                    )}

                    <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary">
                      {latestRun.steps.map((step) => {
                        const key = `${latestRun.runId}-${step.stepIndex}`;
                        const isOpen = Boolean(expandedSteps[key]);
                        return (
                          <div key={key} className="p-2.5 space-y-2">
                            <button
                              type="button"
                              onClick={() => toggleStepJson(key)}
                              className="w-full flex items-center justify-between gap-2 text-left"
                            >
                              <div className="flex items-center gap-2 min-w-0">
                                {isOpen ? (
                                  <ChevronDown className="h-3.5 w-3.5 text-fg-muted shrink-0" />
                                ) : (
                                  <ChevronRight className="h-3.5 w-3.5 text-fg-muted shrink-0" />
                                )}
                                {step.status === "completed" ? (
                                  <CheckCircle2 className="h-3.5 w-3.5 text-status-success shrink-0" />
                                ) : (
                                  <XCircle className="h-3.5 w-3.5 text-status-error shrink-0" />
                                )}
                                <span className="text-[12px] font-medium text-fg-primary truncate">
                                  {step.operationName}
                                </span>
                                <span className="text-[11px] text-fg-secondary truncate">
                                  — {step.summary}
                                </span>
                              </div>
                              <span className="font-mono text-[11px] text-fg-muted shrink-0">
                                {step.durationMs} ms
                              </span>
                            </button>

                            {isOpen && (
                              <div className="pl-5 space-y-1.5">
                                <div className="font-mono text-[11px] text-fg-muted">
                                  Command: {step.reaSubcommand} (exit {step.exitCode ?? "n/a"})
                                </div>
                                {step.errorMessage && (
                                  <div className="text-[12px] text-status-error">
                                    {step.errorMessage}
                                  </div>
                                )}
                                <pre className="p-2.5 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary overflow-x-auto max-h-64 overflow-y-auto">
                                  {step.outputJson
                                    ? JSON.stringify(step.outputJson, null, 2)
                                    : step.rawStdout || "No output captured."}
                                </pre>
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>

        {/* Footer Safety Reminder */}
        <div className="flex items-center gap-2 text-[11px] text-fg-muted pt-1">
          <Plug className="h-3.5 w-3.5 text-accent shrink-0" />
          <span>
            Phase 4 Bridge operates strictly read-only against unmodified REA Autopilot via
            fixed-argv WSL2 calls. Original imported files are never altered or executed.
          </span>
        </div>
      </div>
    </div>
  );
}
