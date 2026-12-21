import { useEffect } from "react";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  Download,
  Lock,
  ShieldCheck,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import { useDependencyStore } from "@/stores/dependencyStore";
import { StatusPill } from "@/components/common/StatusPill";
import { formatStorageBytes } from "@/features/tool-manager/toolFormatters";

function formatFixStateLabel(raw: string): string {
  switch (raw.toLowerCase()) {
    case "working":
      return "Working";
    case "degraded":
      return "Degraded";
    case "broken":
      return "Broken";
    case "unverified":
      return "Unverified";
    case "integrated":
      return "Integrated";
    case "notintegrated":
    case "not_integrated":
      return "Not Integrated";
    case "needsconfiguration":
    case "needs_configuration":
      return "Needs Configuration";
    case "unavailable":
      return "Unavailable";
    default:
      return raw;
  }
}

export function OneClickFixModal() {
  const fixResult = useDependencyStore((s) => s.fixResult);
  const batchFixResult = useDependencyStore((s) => s.batchFixResult);
  const fixingToolId = useDependencyStore((s) => s.fixingToolId);
  const fixToolOneClick = useDependencyStore((s) => s.fixToolOneClick);
  const closeFixResult = useDependencyStore((s) => s.closeFixResult);

  const open = Boolean(fixResult || batchFixResult);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !fixingToolId) closeFixResult();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeFixResult, fixingToolId, open]);

  if (!open) return null;

  // Mode 1: Explicit User Permission Prompt before Download / Install / Elevation
  if (fixResult?.requiresPermission && fixResult.permissionRequest) {
    const perm = fixResult.permissionRequest;
    const busy = fixingToolId === perm.toolId;
    return (
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Download & Setup Permission Required"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget && !busy) closeFixResult();
        }}
        className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
      >
        <div className="w-full max-w-2xl bg-panel-primary border border-border-subtle shadow-2xl flex flex-col max-h-[88vh] overflow-hidden">
          <div className="px-4 py-3 border-b border-border-subtle bg-panel-secondary flex items-center justify-between gap-2 shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <Download className="h-4 w-4 text-accent shrink-0" />
              <h2 className="text-section font-semibold text-fg-primary truncate">
                Permission Required — {perm.displayName}
              </h2>
              <span className="shrink-0 whitespace-nowrap">
                <StatusPill variant="warning">Explicit Approval</StatusPill>
              </span>
            </div>
            <button
              type="button"
              disabled={busy}
              aria-label="Close permission dialog"
              onClick={closeFixResult}
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover disabled:opacity-40"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="p-4 overflow-y-auto space-y-4 text-secondary">
            <div className="p-3 bg-panel-secondary border border-status-warning/40 flex items-start gap-2.5">
              <Lock className="h-4 w-4 text-status-warning shrink-0 mt-0.5" />
              <div className="space-y-1">
                <div className="font-medium text-fg-primary">{perm.actionLabel}</div>
                <p className="text-[12px] text-fg-secondary">
                  Antibits never downloads packages, modifies system directories, or triggers
                  elevation silently. Review the verified official source below before granting
                  permission.
                </p>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 p-3 bg-panel-secondary border border-border-subtle text-[12px]">
              <div>
                <div className="text-fg-muted text-[11px]">Official Source</div>
                <div className="text-fg-primary font-medium">{perm.sourceProvider}</div>
              </div>
              <div>
                <div className="text-fg-muted text-[11px]">Publisher</div>
                <div className="text-fg-primary">{perm.publisher}</div>
              </div>
              <div>
                <div className="text-fg-muted text-[11px]">Allowlisted Package ID</div>
                <div className="font-mono text-fg-primary">{perm.packageId ?? "Built-in Feature"}</div>
              </div>
              <div>
                <div className="text-fg-muted text-[11px]">Resolved Version / Est. Download</div>
                <div className="font-mono text-fg-primary">
                  {perm.resolvedVersion ?? "Official Latest"} ·{" "}
                  {formatStorageBytes(perm.estimatedDownloadBytes)}
                </div>
              </div>
              <div className="sm:col-span-2">
                <div className="text-fg-muted text-[11px]">Integrity Verification</div>
                <div className="text-status-success">{perm.integrityMechanism}</div>
              </div>
              {perm.expectedSha256 && (
                <div className="sm:col-span-2">
                  <div className="text-fg-muted text-[11px]">Official Manifest SHA-256</div>
                  <div className="font-mono text-[11px] text-fg-secondary break-all">
                    {perm.expectedSha256}
                  </div>
                </div>
              )}
              <div className="sm:col-span-2">
                <div className="text-fg-muted text-[11px]">Official URL</div>
                <div className="font-mono text-[11px] text-status-info break-all">
                  {perm.officialUrl}
                </div>
              </div>
              <div className="sm:col-span-2">
                <div className="text-fg-muted text-[11px]">Privilege Elevation</div>
                <div className="flex flex-wrap items-center gap-2 mt-0.5">
                  <span className="shrink-0 whitespace-nowrap">
                    <StatusPill variant={perm.elevationRequired ? "warning" : "success"}>
                      {perm.elevationRequired
                        ? "Scoped Elevation Prompt Required"
                        : "Standard User Scope"}
                    </StatusPill>
                  </span>
                  {perm.elevationReason && (
                    <span className="text-[11px] text-fg-secondary">{perm.elevationReason}</span>
                  )}
                </div>
              </div>
              <div className="sm:col-span-2">
                <div className="text-fg-muted text-[11px]">Exact Command Preview</div>
                <div className="mt-1 p-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary break-all">
                  {perm.commandPreview}
                </div>
              </div>
            </div>
          </div>

          <div className="px-4 py-3 border-t border-border-subtle bg-panel-secondary flex items-center justify-between gap-3 shrink-0">
            <span className="inline-flex items-center gap-1.5 text-[11px] text-fg-muted min-w-0">
              <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
              <span>Antibits stays non-elevated; existing verified tools remain untouched.</span>
            </span>
            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                disabled={busy}
                onClick={closeFixResult}
                className="px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover whitespace-nowrap shrink-0 disabled:opacity-40"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => void fixToolOneClick(perm.toolId, true)}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 whitespace-nowrap shrink-0 disabled:opacity-50"
              >
                <Download className="h-3.5 w-3.5 shrink-0" />
                {busy ? "Installing..." : "Grant Permission & Install"}
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  // Mode 2: Single Tool One-Click Fix Report
  if (fixResult) {
    return (
      <div
        role="dialog"
        aria-modal="true"
        aria-label="One-Click Fix Report"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) closeFixResult();
        }}
        className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
      >
        <div className="w-full max-w-2xl bg-panel-primary border border-border-subtle shadow-2xl flex flex-col max-h-[85vh] overflow-hidden">
          <div className="px-4 py-3 border-b border-border-subtle bg-panel-secondary flex items-center justify-between gap-2 shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <Zap className="h-4 w-4 text-accent shrink-0" />
              <h2 className="text-section font-semibold text-fg-primary truncate">
                One-Click Fix — {fixResult.displayName}
              </h2>
              <StatusPill variant={fixResult.fixed ? "success" : "warning"}>
                {fixResult.fixed ? "Fixed & Verified" : "Attention Needed"}
              </StatusPill>
            </div>
            <button
              type="button"
              aria-label="Close fix report"
              onClick={closeFixResult}
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="p-4 overflow-y-auto space-y-4 text-secondary">
            <div className="p-3 bg-panel-secondary border border-border-subtle space-y-2">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-medium text-fg-primary">{fixResult.summaryMessage}</span>
                <span className="font-mono text-[11px] text-fg-muted">{fixResult.fixId}</span>
              </div>
              <div className="flex flex-wrap items-center gap-4 text-[12px] font-mono">
                <span className="inline-flex items-center gap-1.5 text-fg-secondary">
                  Working:{" "}
                  <span className="text-fg-muted">
                    {formatFixStateLabel(fixResult.previousWorking)}
                  </span>
                  <ArrowRight className="h-3 w-3 text-accent" />
                  <span className="text-status-success">
                    {formatFixStateLabel(fixResult.newWorking)}
                  </span>
                </span>
                <span className="inline-flex items-center gap-1.5 text-fg-secondary">
                  Integration:{" "}
                  <span className="text-fg-muted">
                    {formatFixStateLabel(fixResult.previousIntegrated)}
                  </span>
                  <ArrowRight className="h-3 w-3 text-accent" />
                  <span className="text-status-success">
                    {formatFixStateLabel(fixResult.newIntegrated)}
                  </span>
                </span>
              </div>
            </div>

            {fixResult.actionsTaken.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
                  Actions Applied
                </div>
                <ul className="p-3 bg-panel-secondary border border-border-subtle space-y-1 text-[12px] text-fg-primary">
                  {fixResult.actionsTaken.map((act, idx) => (
                    <li key={idx} className="flex items-start gap-2">
                      <CheckCircle2 className="h-3.5 w-3.5 text-status-success shrink-0 mt-0.5" />
                      <span>{act}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            {fixResult.checks.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
                  Live Verification Checks ({fixResult.checks.length})
                </div>
                <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-secondary">
                  {fixResult.checks.map((chk, idx) => (
                    <div key={idx} className="p-2.5 space-y-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="inline-flex items-center gap-1.5 font-medium text-fg-primary">
                          {chk.passed ? (
                            <CheckCircle2 className="h-3.5 w-3.5 text-status-success shrink-0" />
                          ) : (
                            <AlertTriangle className="h-3.5 w-3.5 text-status-warning shrink-0" />
                          )}
                          {chk.name}
                        </span>
                        <StatusPill variant={chk.passed ? "success" : "warning"}>
                          {chk.statusLabel}
                        </StatusPill>
                      </div>
                      <p className="text-[12px] text-fg-secondary break-words">{chk.detail}</p>
                    </div>
                  ))}
                </div>
              </div>
            )}

            {fixResult.recoveryHint && (
              <div className="p-2.5 bg-panel-secondary border border-status-warning/40 text-[12px] font-mono text-status-warning break-words">
                Hint: {fixResult.recoveryHint}
              </div>
            )}
          </div>

          <div className="px-4 py-2.5 border-t border-border-subtle bg-panel-secondary flex items-center justify-between shrink-0">
            <span className="inline-flex items-center gap-1.5 text-[11px] text-fg-muted">
              <ShieldCheck className="h-3.5 w-3.5 text-status-success" />
              Recorded in tamper-evident audit chain &amp; verified live.
            </span>
            <button
              type="button"
              onClick={closeFixResult}
              className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
            >
              Done
            </button>
          </div>
        </div>
      </div>
    );
  }

  // Mode 3: Batch Fix All Issues Report
  if (batchFixResult) {
    return (
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Batch Tool Remediation Report"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) closeFixResult();
        }}
        className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
      >
        <div className="w-full max-w-2xl bg-panel-primary border border-border-subtle shadow-2xl flex flex-col max-h-[85vh] overflow-hidden">
          <div className="px-4 py-3 border-b border-border-subtle bg-panel-secondary flex items-center justify-between gap-2 shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <Wrench className="h-4 w-4 text-accent shrink-0" />
              <h2 className="text-section font-semibold text-fg-primary truncate">
                Batch One-Click Tool Remediation
              </h2>
              <StatusPill variant={batchFixResult.fixedCount > 0 ? "success" : "info"}>
                {batchFixResult.fixedCount}/{batchFixResult.attemptedCount} Fixed
              </StatusPill>
            </div>
            <button
              type="button"
              aria-label="Close batch fix report"
              onClick={closeFixResult}
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="p-4 overflow-y-auto space-y-3 text-secondary">
            <div className="p-3 bg-panel-secondary border border-border-subtle font-medium text-fg-primary">
              {batchFixResult.summaryMessage}
            </div>

            {batchFixResult.results.length > 0 && (
              <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-secondary">
                {batchFixResult.results.map((item) => (
                  <div key={item.fixId} className="p-2.5 flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-medium text-fg-primary">{item.displayName}</div>
                      <div className="font-mono text-[11px] text-fg-muted">
                        Working: {formatFixStateLabel(item.previousWorking)} →{" "}
                        {formatFixStateLabel(item.newWorking)} · Integration:{" "}
                        {formatFixStateLabel(item.previousIntegrated)} →{" "}
                        {formatFixStateLabel(item.newIntegrated)}
                      </div>
                    </div>
                    <StatusPill variant={item.fixed ? "success" : "warning"}>
                      {item.fixed ? "Fixed" : "Review"}
                    </StatusPill>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="px-4 py-2.5 border-t border-border-subtle bg-panel-secondary flex justify-end shrink-0">
            <button
              type="button"
              onClick={closeFixResult}
              className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
            >
              Done
            </button>
          </div>
        </div>
      </div>
    );
  }

  return null;
}
