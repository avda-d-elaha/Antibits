import { useEffect } from "react";
import { AlertCircle } from "lucide-react";
import { useSettingsStore } from "@/stores/settingsStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";

export function UnsavedChangesDialog() {
  const pendingTabId = useWorkspaceStore((s) => s.pendingCloseTabId);
  const tabs = useWorkspaceStore((s) => s.tabs);
  const confirmClose = useWorkspaceStore((s) => s.confirmClosePendingTab);
  const cancelClose = useWorkspaceStore((s) => s.cancelClosePendingTab);
  const discardDraft = useSettingsStore((s) => s.discardDraft);
  const saveDraft = useSettingsStore((s) => s.saveDraft);

  useEffect(() => {
    if (!pendingTabId) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") cancelClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [cancelClose, pendingTabId]);

  if (!pendingTabId) return null;
  const tab = tabs.find((t) => t.id === pendingTabId);
  if (!tab) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
      role="dialog"
      aria-modal="true"
      aria-labelledby="unsaved-dialog-title"
    >
      <div className="w-full max-w-md bg-panel-elevated border border-border-subtle p-4 space-y-4">
        <div className="flex items-start gap-3">
          <AlertCircle className="h-5 w-5 text-status-warning shrink-0 mt-0.5" />
          <div className="space-y-1">
            <h2 id="unsaved-dialog-title" className="text-section font-medium text-fg-primary">
              Unsaved changes in {tab.title}
            </h2>
            <p className="text-secondary text-fg-secondary">
              Closing this tab will discard unsaved modifications. Save your changes first or close without saving.
            </p>
          </div>
        </div>
        <div className="flex items-center justify-end gap-2 pt-2 border-t border-border-subtle">
          <button
            type="button"
            onClick={cancelClose}
            className="px-3 py-1.5 text-secondary border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover transition-colors duration-fast"
          >
            Cancel
          </button>
          <button
            type="button"
            onClick={() => {
              if (tab.kind === "settings") discardDraft();
              confirmClose();
            }}
            className="px-3 py-1.5 text-secondary border border-status-error/40 bg-status-error/10 text-status-error hover:bg-status-error/20 transition-colors duration-fast"
          >
            Discard & Close
          </button>
          {tab.kind === "settings" && (
            <button
              type="button"
              onClick={async () => {
                const ok = await saveDraft();
                if (ok) confirmClose();
              }}
              className="px-3 py-1.5 text-secondary bg-accent text-white hover:opacity-90 transition-opacity duration-fast"
            >
              Save & Close
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
