import { AlertTriangle, BookmarkCheck, ShieldAlert, Square } from "lucide-react";
import { useJobStore } from "@/stores/jobStore";

export function ActiveJobCloseDialog() {
  const open = useJobStore((s) => s.closeDialogOpen);
  const closing = useJobStore((s) => s.closingInProgress);
  const jobs = useJobStore((s) => s.jobs);
  const cancelCloseDialog = useJobStore((s) => s.cancelCloseDialog);
  const confirmActiveJobClose = useJobStore((s) => s.confirmActiveJobClose);

  if (!open) return null;

  const activeJobs = jobs.filter((j) => j.status === "running" || j.status === "queued");

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Active Jobs Confirmation"
      className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-4"
    >
      <div className="w-full max-w-lg bg-panel-elevated border border-border-subtle shadow-2xl overflow-hidden">
        <div className="px-4 py-3 border-b border-border-subtle bg-panel-secondary flex items-center gap-2">
          <AlertTriangle className="h-4 w-4 text-status-warning shrink-0" />
          <h2 className="text-section font-semibold text-fg-primary">
            Active Pipeline Job{activeJobs.length === 1 ? "" : "s"} in Progress
          </h2>
        </div>

        <div className="p-4 space-y-3 text-secondary">
          <p className="text-fg-secondary leading-relaxed">
            Antibits will never silently abandon active work. Choose a supported safe shutdown
            option for the {activeJobs.length} active job{activeJobs.length === 1 ? "" : "s"} below:
          </p>

          <div className="border border-border-subtle bg-panel-primary divide-y divide-border-subtle max-h-36 overflow-y-auto">
            {activeJobs.map((j) => (
              <div key={j.jobId} className="px-3 py-2 flex items-center justify-between gap-2 text-[12px]">
                <div className="min-w-0">
                  <div className="text-fg-primary font-medium truncate">{j.title}</div>
                  <div className="font-mono text-[11px] text-fg-muted">
                    {j.jobId} · {j.completedStages}/{j.totalStages} stages completed
                  </div>
                </div>
                <span className="font-mono text-[10px] uppercase text-status-info shrink-0">
                  {j.status}
                </span>
              </div>
            ))}
          </div>

          <div className="p-2.5 bg-panel-primary border border-border-subtle text-[11px] text-fg-muted flex items-start gap-2">
            <ShieldAlert className="h-3.5 w-3.5 text-status-info shrink-0 mt-0.5" />
            <span>
              Saving checkpoints marks active jobs as <strong className="text-fg-primary">Interrupted</strong>{" "}
              so you can resume remaining stages on next launch. Original input files remain untouched.
            </span>
          </div>
        </div>

        <div className="px-4 py-3 border-t border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-end gap-2">
          <button
            type="button"
            disabled={closing}
            onClick={cancelCloseDialog}
            className="px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
          >
            Keep Running
          </button>
          <button
            type="button"
            disabled={closing}
            onClick={() => void confirmActiveJobClose("interrupt_all")}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-status-warning/60 bg-status-warning/10 text-secondary text-status-warning hover:bg-status-warning/20 disabled:opacity-50"
          >
            <BookmarkCheck className="h-3.5 w-3.5" />
            {closing ? "Saving..." : "Save Checkpoint & Close"}
          </button>
          <button
            type="button"
            disabled={closing}
            onClick={() => void confirmActiveJobClose("cancel_all")}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-status-error/90 text-white text-secondary font-medium hover:opacity-90 disabled:opacity-50"
          >
            <Square className="h-3.5 w-3.5" />
            {closing ? "Stopping..." : "Cancel Job & Close"}
          </button>
        </div>
      </div>
    </div>
  );
}
