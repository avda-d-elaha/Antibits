import { useEffect, useRef } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  HardDrive,
  History,
  Lock,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Square,
  Wrench,
} from "lucide-react";
import { useDependencyStore } from "@/stores/dependencyStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { StatusPill } from "@/components/common/StatusPill";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { ParticleWaveform } from "@/components/feedback/ParticleWaveform";
import { formatStorageBytes } from "@/features/tool-manager/toolFormatters";
import type { SetupMode } from "@/types/discovery";
import type { DependencyActionType, DependencyItemStatus, DependencyRunStatus } from "@/types/dependencies";

function actionBadge(action: DependencyActionType): {
  label: string;
  variant: "success" | "info" | "warning" | "error" | "neutral";
} {
  switch (action) {
    case "reuse_existing":
      return { label: "Reuse Verified", variant: "success" };
    case "install_winget":
      return { label: "Trusted Winget", variant: "info" };
    case "install_wsl_apt":
      return { label: "WSL APT (GPG)", variant: "info" };
    case "manual_guidance":
      return { label: "Manual / OS Feature", variant: "warning" };
    case "blocked_incompatible":
      return { label: "Blocked", variant: "error" };
    default:
      return { label: "Skip", variant: "neutral" };
  }
}

function itemStatusBadge(status: DependencyItemStatus): {
  label: string;
  variant: "success" | "info" | "warning" | "error" | "neutral";
} {
  switch (status) {
    case "completed":
      return { label: "Completed", variant: "success" };
    case "skipped_already_verified":
      return { label: "Reused Verified", variant: "success" };
    case "requires_elevation":
      return { label: "Elevation Required", variant: "warning" };
    case "manual_required":
      return { label: "Manual Step", variant: "warning" };
    case "blocked_by_dependency":
      return { label: "Blocked by Dep", variant: "warning" };
    case "rolled_back":
      return { label: "Rolled Back", variant: "error" };
    case "failed":
      return { label: "Failed", variant: "error" };
    case "cancelled":
      return { label: "Cancelled", variant: "neutral" };
    default:
      return { label: status.replace(/_/g, " "), variant: "info" };
  }
}

function runStatusBadge(status: DependencyRunStatus): {
  label: string;
  variant: "success" | "info" | "warning" | "error" | "neutral";
} {
  switch (status) {
    case "completed":
      return { label: "Completed", variant: "success" };
    case "partial_failure":
      return { label: "Partial / Action Needed", variant: "warning" };
    case "failed":
      return { label: "Failed", variant: "error" };
    case "cancelled":
      return { label: "Cancelled", variant: "neutral" };
    default:
      return { label: status, variant: "info" };
  }
}

export function DependencyManagerPanel() {
  const tools = useDiscoveryStore((s) => s.bundle.tools);
  const mode = useDependencyStore((s) => s.mode);
  const selectedToolIds = useDependencyStore((s) => s.selectedToolIds);
  const planPreview = useDependencyStore((s) => s.planPreview);
  const planning = useDependencyStore((s) => s.planning);
  const executing = useDependencyStore((s) => s.executing);
  const progress = useDependencyStore((s) => s.progress);
  const activeRun = useDependencyStore((s) => s.activeRun);
  const runs = useDependencyStore((s) => s.runs);
  const error = useDependencyStore((s) => s.error);

  const loadInitial = useDependencyStore((s) => s.loadInitial);
  const setMode = useDependencyStore((s) => s.setMode);
  const toggleCustomTool = useDependencyStore((s) => s.toggleCustomTool);
  const previewPlan = useDependencyStore((s) => s.previewPlan);
  const executeApprovedPlan = useDependencyStore((s) => s.executeApprovedPlan);
  const cancelActiveRun = useDependencyStore((s) => s.cancelActiveRun);
  const selectRun = useDependencyStore((s) => s.selectRun);
  const clearError = useDependencyStore((s) => s.clearError);
  const auditSectionRef = useRef<HTMLDivElement | null>(null);
  const prevRunIdRef = useRef<string | null>(null);

  useEffect(() => {
    void loadInitial();
    if (!planPreview && tools.length > 0) {
      void previewPlan(false);
    }
  }, [loadInitial, planPreview, previewPlan, tools.length]);

  useEffect(() => {
    if (activeRun && prevRunIdRef.current && activeRun.runId !== prevRunIdRef.current) {
      auditSectionRef.current?.scrollIntoView?.({ behavior: "smooth", block: "nearest" });
    }
    prevRunIdRef.current = activeRun?.runId ?? null;
  }, [activeRun]);

  const missingOrDegradedItems = (planPreview?.items ?? []).filter(
    (i) => i.action !== "reuse_existing"
  );
  const actionableItems = (planPreview?.items ?? []).filter(
    (i) =>
      i.action === "install_winget" ||
      i.action === "install_wsl_apt" ||
      i.action === "manual_guidance"
  );

  return (
    <div className="space-y-4">
      {error && <ErrorBanner error={error} onDismiss={clearError} />}

      {/* Mode Selection + Live Official Source Probe */}
      <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div className="text-section font-semibold text-fg-primary">
              Dependency Selection &amp; Trusted Acquisition Plan
            </div>
            <p className="text-[12px] text-fg-muted">
              Reuses all verified installations automatically. Only allowlisted official sources (Microsoft winget SHA-256, Ubuntu APT GPG) are permitted.
            </p>
          </div>

          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={planning || executing}
              onClick={() => void previewPlan(true)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-40"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${planning ? "animate-spin" : ""}`} />
              {planning ? "Probing Sources..." : "Probe Official Metadata"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
          {(
            [
              {
                id: "recommended" as SetupMode,
                title: "Recommended Setup",
                desc: "Reuse verified tools, install only missing essentials, exclude optional tools.",
              },
              {
                id: "custom" as SetupMode,
                title: "Custom Setup",
                desc: "Select individual missing components with dependency order and compatibility checks.",
              },
              {
                id: "use_existing" as SetupMode,
                title: "Use Existing Setup",
                desc: "Zero downloads and zero installations; preserve current host environment.",
              },
            ] as const
          ).map((opt) => {
            const active = mode === opt.id;
            return (
              <button
                key={opt.id}
                type="button"
                disabled={executing}
                onClick={() => void setMode(opt.id)}
                aria-pressed={active}
                className={`p-3 text-left border transition-colors duration-fast ${
                  active
                    ? "border-accent bg-accent-muted"
                    : "border-border-subtle bg-panel-primary hover:bg-hover"
                }`}
              >
                <div className="text-secondary font-medium text-fg-primary">{opt.title}</div>
                <div className="text-[11px] text-fg-muted mt-0.5 leading-snug">{opt.desc}</div>
              </button>
            );
          })}
        </div>

        {/* Summary Metrics Strip */}
        {planPreview && (
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2 text-secondary">
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted">Reused Verified</div>
              <div className="font-mono text-[15px] text-status-success mt-0.5">
                {planPreview.reusableCount}
              </div>
            </div>
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted">Queued Actions</div>
              <div className="font-mono text-[15px] text-fg-primary mt-0.5">
                {planPreview.actionableInstallCount}
              </div>
            </div>
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted">Est. Download</div>
              <div className="font-mono text-[15px] text-fg-primary mt-0.5">
                {formatStorageBytes(planPreview.totalDownloadBytes)}
              </div>
            </div>
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted">Est. Install</div>
              <div className="font-mono text-[15px] text-fg-primary mt-0.5">
                {formatStorageBytes(planPreview.totalInstallBytes)}
              </div>
            </div>
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted flex items-center gap-1">
                <HardDrive className="h-3 w-3" /> Free Space
              </div>
              <div
                className={`font-mono text-[15px] mt-0.5 ${
                  planPreview.diskSpaceSufficient ? "text-status-success" : "text-status-error"
                }`}
              >
                {formatStorageBytes(planPreview.availableDiskBytes)}
              </div>
            </div>
            <div className="p-2.5 bg-panel-primary border border-border-subtle">
              <div className="text-[10px] uppercase text-fg-muted flex items-center gap-1">
                <Lock className="h-3 w-3" /> Elevation
              </div>
              <div
                className={`font-mono text-[13px] mt-1 ${
                  planPreview.elevationRequired ? "text-status-warning" : "text-status-success"
                }`}
              >
                {planPreview.elevationRequired ? "Scoped Required" : "Not Needed"}
              </div>
            </div>
          </div>
        )}

        {/* Warnings & Local-Only Privacy Disclosure */}
        {planPreview?.localOnlyWarning && (
          <div className="p-2.5 border border-status-info/40 bg-panel-primary text-[12px] text-fg-secondary flex items-start gap-2">
            <ShieldCheck className="h-4 w-4 text-status-info shrink-0 mt-0.5" />
            <span>{planPreview.localOnlyWarning}</span>
          </div>
        )}

        {planPreview && planPreview.warnings.length > 0 && (
          <div className="p-2.5 border border-status-warning/40 bg-panel-primary space-y-1">
            <div className="flex items-center gap-1.5 text-[12px] font-medium text-status-warning">
              <AlertTriangle className="h-3.5 w-3.5" />
              Pre-Flight Advisories
            </div>
            <ul className="list-disc list-inside text-[11px] text-fg-secondary space-y-0.5">
              {planPreview.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          </div>
        )}
      </div>

      {/* Custom Component Picker (Only missing/non-verified tools are selectable; verified tools are locked Reused) */}
      {mode === "custom" && planPreview && (
        <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2.5">
          <div className="flex items-center justify-between">
            <span className="text-secondary font-medium text-fg-primary">
              Select Missing Components to Acquire ({missingOrDegradedItems.length} missing/degraded ·{" "}
              {planPreview.reusableCount} already verified &amp; protected)
            </span>
          </div>
          {missingOrDegradedItems.length === 0 ? (
            <div className="p-3 bg-panel-primary border border-border-subtle text-[12px] text-status-success flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              All registered components are already installed and verified working. Zero installations required.
            </div>
          ) : (
            <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary">
              {missingOrDegradedItems.map((item) => {
                const checked = selectedToolIds.includes(item.toolId);
                const badge = actionBadge(item.action);
                return (
                  <label
                    key={item.toolId}
                    className={`flex items-start justify-between gap-3 p-3 text-secondary ${
                      !item.compatible ? "opacity-50 cursor-not-allowed" : "hover:bg-hover/40 cursor-pointer"
                    }`}
                  >
                    <div className="flex items-start gap-2.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={checked}
                        disabled={!item.compatible || executing}
                        onChange={() => void toggleCustomTool(item.toolId)}
                        className="mt-1 h-3.5 w-3.5 accent-[var(--accent)]"
                      />
                      <div className="min-w-0 space-y-0.5">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="font-medium text-fg-primary">{item.displayName}</span>
                          <span className="font-mono text-[11px] text-fg-muted">{item.toolId}</span>
                          <StatusPill variant={badge.variant}>{badge.label}</StatusPill>
                          {item.elevationRequired && (
                            <StatusPill variant="warning">Scoped Elevation</StatusPill>
                          )}
                        </div>
                        <div className="text-[11px] text-fg-secondary">
                          {item.sourceProvider}
                          {item.packageId ? ` · pkg: ${item.packageId}` : ""} ·{" "}
                          {item.integrityMechanism}
                        </div>
                        {item.dependencies.length > 0 && (
                          <div className="font-mono text-[10px] text-fg-muted">
                            Prerequisites: {item.dependencies.join(", ")}
                          </div>
                        )}
                      </div>
                    </div>
                    <div className="font-mono text-[11px] text-fg-muted shrink-0">
                      {formatStorageBytes(item.installBytes)}
                    </div>
                  </label>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Proposed Changes Preview & Explicit Approval Gate */}
      {planPreview && (
        <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-secondary font-semibold text-fg-primary">
                Proposed Changes Review (Explicit Approval Gate)
              </div>
              <div className="text-[11px] text-fg-muted">
                {actionableItems.length === 0
                  ? `No downloads required — all ${planPreview.reusableCount} operational components are preserved.`
                  : `${actionableItems.length} component(s) queued in dependency order. Review official source metadata before approving.`}
              </div>
            </div>

            <div className="flex items-center gap-2">
              {executing ? (
                <button
                  type="button"
                  onClick={() => void cancelActiveRun()}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-status-error/50 bg-status-error/10 text-secondary text-status-error hover:bg-status-error/20"
                >
                  <Square className="h-3 w-3" />
                  Cancel Acquisition
                </button>
              ) : (
                <button
                  type="button"
                  disabled={!planPreview.canExecute || planning}
                  onClick={() => void executeApprovedPlan()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40 disabled:cursor-not-allowed"
                >
                  <Download className="h-3.5 w-3.5" />
                  Approve &amp; Execute Plan
                </button>
              )}
            </div>
          </div>

          {executing && (
            <div className="p-3 bg-panel-primary border border-accent/40 flex flex-wrap items-center justify-between gap-2">
              <ParticleWaveform
                active
                label={progress?.message ?? "Verifying official sources and executing approved dependency plan..."}
              />
              {progress && (
                <span className="font-mono text-[11px] text-fg-secondary">
                  Step {progress.stepIndex} / {progress.totalSteps} · {progress.displayName}
                </span>
              )}
            </div>
          )}

          {actionableItems.length > 0 && (
            <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary">
              {actionableItems.map((item) => {
                const badge = actionBadge(item.action);
                return (
                  <div key={item.toolId} className="p-3 space-y-1.5 text-[12px]">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <span className="font-medium text-fg-primary">{item.displayName}</span>
                        <StatusPill variant={badge.variant}>{badge.label}</StatusPill>
                        {item.liveMetadata?.sourceVerified && (
                          <StatusPill variant="success">Official Source Verified</StatusPill>
                        )}
                      </div>
                      <span className="font-mono text-[11px] text-fg-muted">
                        DL ~{formatStorageBytes(item.downloadBytes)} · Disk{" "}
                        {formatStorageBytes(item.installBytes)}
                      </span>
                    </div>

                    <div className="grid grid-cols-1 md:grid-cols-2 gap-1.5 font-mono text-[11px] text-fg-secondary">
                      <div>Publisher: {item.publisher}</div>
                      <div>
                        Version:{" "}
                        {item.liveMetadata?.resolvedVersion ?? "Probe Official Metadata to resolve"}
                      </div>
                      <div className="break-all">Source: {item.officialUrl}</div>
                      <div>Integrity: {item.integrityMechanism}</div>
                    </div>

                    {item.liveMetadata?.installerSha256 && (
                      <div className="font-mono text-[10px] text-status-success break-all">
                        Official SHA-256: {item.liveMetadata.installerSha256}
                      </div>
                    )}

                    {item.liveMetadata && (
                      <div className="text-[11px] text-fg-muted">{item.liveMetadata.probeNote}</div>
                    )}

                    {item.elevationRequired && item.elevationReason && (
                      <div className="text-[11px] text-status-warning flex items-start gap-1.5">
                        <ShieldAlert className="h-3.5 w-3.5 shrink-0 mt-0.5" />
                        <span>{item.elevationReason}</span>
                      </div>
                    )}

                    {item.manualCommandHint && (
                      <div className="p-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-secondary break-all">
                        Trusted Command: {item.manualCommandHint}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Active / Selected Execution Result + Partial Failure Recovery & Audit History */}
      <div ref={auditSectionRef} className="grid grid-cols-1 lg:grid-cols-[260px_1fr] gap-3">
        <div className="p-3 bg-panel-secondary border border-border-subtle space-y-2">
          <div className="flex items-center gap-1.5 text-[11px] uppercase tracking-wider text-fg-muted font-medium">
            <History className="h-3.5 w-3.5" />
            Dependency &amp; Repair Audit ({runs.length})
          </div>
          {runs.length === 0 ? (
            <div className="text-[12px] text-fg-muted py-2">
              No dependency installation or repair runs persisted yet.
            </div>
          ) : (
            <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary max-h-64 overflow-y-auto">
              {runs.map((run) => {
                const selected = activeRun?.runId === run.runId;
                const b = runStatusBadge(run.status);
                return (
                  <button
                    key={run.runId}
                    type="button"
                    onClick={() => selectRun(run)}
                    className={`w-full p-2.5 text-left space-y-1 transition-colors duration-fast ${
                      selected ? "bg-accent-muted" : "hover:bg-hover"
                    }`}
                  >
                    <div className="flex items-center justify-between gap-1">
                      <span className="font-mono text-[11px] text-fg-primary truncate">
                        {run.runId}
                      </span>
                      <StatusPill variant={b.variant}>{b.label}</StatusPill>
                    </div>
                    <div className="text-[11px] text-fg-muted truncate">
                      {run.operationKind === "repair_workflow" ? "Repair Workflow" : "Dependency Plan"} ·{" "}
                      {run.items.length} item(s)
                    </div>
                  </button>
                );
              })}
            </div>
          )}
        </div>

        <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
          {!activeRun ? (
            <div className="text-[12px] text-fg-muted flex items-center gap-2 py-4">
              <Wrench className="h-4 w-4 text-accent" />
              <span>
                Select an audit run on the left, approve a dependency plan above, or click Repair Integration on any tool to inspect verified step results.
              </span>
            </div>
          ) : (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2.5">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-secondary font-semibold text-fg-primary">
                      {activeRun.runId}
                    </span>
                    <StatusPill variant={runStatusBadge(activeRun.status).variant}>
                      {runStatusBadge(activeRun.status).label}
                    </StatusPill>
                  </div>
                  <div className="text-[12px] text-fg-secondary mt-0.5">
                    {activeRun.summaryMessage}
                  </div>
                </div>
                <div className="font-mono text-[11px] text-fg-muted">
                  Done: {activeRun.completedCount} · Failed: {activeRun.failedCount} · Reused/Skipped:{" "}
                  {activeRun.skippedCount}
                </div>
              </div>

              {activeRun.items.length === 0 ? (
                <div className="text-[12px] text-status-success">
                  Zero package mutations performed; all existing verified tools remain untouched.
                </div>
              ) : (
                <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-primary">
                  {activeRun.items.map((item) => {
                    const sb = itemStatusBadge(item.status);
                    return (
                      <div key={item.itemId} className="p-3 space-y-1.5 text-[12px]">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="flex items-center gap-2">
                            <span className="font-medium text-fg-primary">{item.displayName}</span>
                            <StatusPill variant={sb.variant}>{sb.label}</StatusPill>
                            <StatusPill variant="neutral">
                              Integrity: {item.integrityStatus.replace(/_/g, " ")}
                            </StatusPill>
                            {item.rollbackPerformed && (
                              <StatusPill variant="info">Staging Cleaned</StatusPill>
                            )}
                          </div>
                          {item.durationMs != null && (
                            <span className="font-mono text-[11px] text-fg-muted">
                              {item.durationMs} ms
                            </span>
                          )}
                        </div>
                        <div className="text-fg-secondary">{item.message}</div>
                        {item.failureReason && (
                          <div className="font-mono text-[11px] text-status-warning">
                            Detail: {item.failureReason}
                          </div>
                        )}
                        {item.recoveryAction && (
                          <div className="p-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary break-all">
                            Recovery: {item.recoveryAction}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
