import { useEffect } from "react";
import { AlertTriangle, CheckCircle2, ShieldCheck, Wrench, X } from "lucide-react";
import { useDependencyStore } from "@/stores/dependencyStore";
import { StatusPill } from "@/components/common/StatusPill";

export function RepairWorkflowModal() {
  const result = useDependencyStore((s) => s.repairResult);
  const closeRepairResult = useDependencyStore((s) => s.closeRepairResult);

  useEffect(() => {
    if (!result) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") closeRepairResult();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [closeRepairResult, result]);

  if (!result) return null;

  const badgeVariant =
    result.overallStatus === "completed"
      ? "success"
      : result.overallStatus === "partial_failure"
        ? "warning"
        : "error";

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Tool Repair & Verification Report"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) closeRepairResult();
      }}
      className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
    >
      <div className="w-full max-w-2xl bg-panel-primary border border-border-subtle shadow-2xl flex flex-col max-h-[85vh] overflow-hidden">
        <div className="px-4 py-3 border-b border-border-subtle bg-panel-secondary flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <Wrench className="h-4 w-4 text-accent shrink-0" />
            <h2 className="text-section font-semibold text-fg-primary truncate">
              Repair &amp; Integrity Workflow — {result.displayName}
            </h2>
            <StatusPill variant={badgeVariant}>
              {result.overallStatus === "completed"
                ? "Verified"
                : result.overallStatus === "partial_failure"
                  ? "Findings"
                  : "Failed"}
            </StatusPill>
          </div>
          <button
            type="button"
            aria-label="Close repair report"
            onClick={closeRepairResult}
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="p-4 overflow-y-auto space-y-4 text-secondary">
          <div className="p-3 bg-panel-secondary border border-border-subtle space-y-1">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-medium text-fg-primary">{result.summaryMessage}</span>
              <span className="font-mono text-[11px] text-fg-muted">{result.runId}</span>
            </div>
            {result.authenticodeStatus && (
              <div className="font-mono text-[11px] text-status-info">
                Authenticode: {result.authenticodeStatus}
              </div>
            )}
          </div>

          <div className="space-y-2">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
              Non-Destructive Verification Steps ({result.checks.length})
            </div>
            <div className="divide-y divide-border-subtle border border-border-subtle bg-panel-secondary">
              {result.checks.map((chk, idx) => (
                <div key={idx} className="p-3 space-y-1">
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
                  {chk.actionTaken && (
                    <div className="font-mono text-[11px] text-accent">
                      Action Taken: {chk.actionTaken}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
              Recommended Recovery Actions
            </div>
            <ul className="p-3 bg-panel-secondary border border-border-subtle space-y-1 text-[12px] text-fg-secondary">
              {result.recommendedActions.map((act, i) => (
                <li key={i} className="font-mono break-words">
                  • {act}
                </li>
              ))}
            </ul>
          </div>

          <div className="flex items-center gap-1.5 text-[11px] text-fg-muted">
            <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
            <span>
              Non-destructive repair persisted to SQLite audit history. Existing verified binaries and REA Autopilot were not overwritten.
            </span>
          </div>
        </div>

        <div className="px-4 py-2.5 border-t border-border-subtle bg-panel-secondary flex justify-end shrink-0">
          <button
            type="button"
            onClick={closeRepairResult}
            className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
          >
            Done
          </button>
        </div>
      </div>
    </div>
  );
}
