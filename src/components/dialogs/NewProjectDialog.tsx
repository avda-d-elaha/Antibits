import { useEffect, useState } from "react";
import { FilePlus2, FolderOpen, ShieldCheck, X } from "lucide-react";
import { ipc } from "@/services/ipc";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";

function deriveDefaultProjectName(inputPath: string): string {
  const cleaned = inputPath.trim().replace(/[\\/]+$/, "");
  if (!cleaned) return "";
  const seg = cleaned.split(/[\\/]/).pop() ?? "";
  return seg.replace(/\.[^.]+$/, "") || seg;
}

export function NewProjectDialog() {
  const open = useProjectStore((s) => s.newProjectDialogOpen);
  const initialPath = useProjectStore((s) => s.newProjectInitialPath);
  const close = useProjectStore((s) => s.closeNewProjectDialog);
  const createProject = useProjectStore((s) => s.createProject);
  const loading = useProjectStore((s) => s.loading);
  const error = useProjectStore((s) => s.error);
  const clearError = useProjectStore((s) => s.clearError);

  const openTab = useWorkspaceStore((s) => s.openTab);
  const setActiveActivity = useWorkspaceStore((s) => s.setActiveActivity);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [projectName, setProjectName] = useState("");
  const [inputPath, setInputPath] = useState("");
  const [environment, setEnvironment] = useState("Windows 11 x64 + WSL2 Ubuntu");
  const [notes, setNotes] = useState("");

  useEffect(() => {
    if (open) {
      setInputPath(initialPath);
      setProjectName(deriveDefaultProjectName(initialPath));
      setNotes("");
      clearError();
    }
  }, [clearError, initialPath, open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close, open]);

  if (!open) return null;

  const handleBrowse = async (directory: boolean) => {
    const picked = await ipc.browseFileOrFolder(directory);
    if (picked) {
      setInputPath(picked);
      if (!projectName.trim()) {
        setProjectName(deriveDefaultProjectName(picked));
      }
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const created = await createProject({
      projectName,
      initialInputPath: inputPath.trim() || undefined,
      selectedEnvironment: environment,
      notes: notes.trim() || undefined,
    });
    if (created) {
      setActiveActivity("explorer");
      openTab("project-overview");
      pushNotification({
        level: "success",
        title: "Project Created",
        message: `'${created.manifest.projectName}' saved atomically (.antibits v1).`,
      });
      void refreshLogs();
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4"
      role="dialog"
      aria-modal="true"
      aria-label="New Antibits Project"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div className="w-full max-w-lg bg-panel-elevated border border-border-subtle overflow-hidden">
        <div className="px-4 py-3 border-b border-border-subtle bg-panel-primary flex items-center justify-between">
          <div className="flex items-center gap-2">
            <FilePlus2 className="h-4 w-4 text-accent" />
            <h2 className="text-section font-semibold text-fg-primary">New Antibits Project</h2>
          </div>
          <button
            type="button"
            onClick={close}
            aria-label="Close New Project dialog"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={(e) => void handleSubmit(e)} className="p-4 space-y-4 text-secondary">
          {error && <ErrorBanner error={error} onDismiss={clearError} />}

          <div className="space-y-1">
            <label htmlFor="new-proj-name" className="block text-fg-primary font-medium">
              Project Name
            </label>
            <input
              id="new-proj-name"
              type="text"
              required
              value={projectName}
              onChange={(e) => setProjectName(e.target.value)}
              placeholder="e.g., SampleDll Verification"
              className="w-full h-8 px-2.5 bg-app border border-border-subtle text-fg-primary focus:border-accent focus:outline-none"
            />
          </div>

          <div className="space-y-1">
            <label htmlFor="new-proj-input" className="block text-fg-primary font-medium">
              Initial File or Folder (Optional, Read-Only)
            </label>
            <div className="flex gap-1.5">
              <input
                id="new-proj-input"
                type="text"
                value={inputPath}
                onChange={(e) => setInputPath(e.target.value)}
                placeholder="e.g., C:\Workspace\Input\sample.dll"
                className="flex-1 h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary focus:border-accent focus:outline-none"
              />
              <button
                type="button"
                onClick={() => void handleBrowse(false)}
                className="px-2.5 h-8 border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover"
              >
                File...
              </button>
              <button
                type="button"
                onClick={() => void handleBrowse(true)}
                className="px-2.5 h-8 border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover"
              >
                <FolderOpen className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          <div className="space-y-1">
            <label htmlFor="new-proj-env" className="block text-fg-primary font-medium">
              Target Environment
            </label>
            <select
              id="new-proj-env"
              value={environment}
              onChange={(e) => setEnvironment(e.target.value)}
              className="w-full h-8 px-2.5 bg-app border border-border-subtle text-fg-primary focus:border-accent focus:outline-none"
            >
              <option value="Windows 11 x64 + WSL2 Ubuntu">Windows 11 x64 + WSL2 Ubuntu</option>
              <option value="Windows 11 x64 Host Only">Windows 11 x64 Host Only</option>
              <option value="Windows Sandbox Isolated">Windows Sandbox Isolated</option>
            </select>
          </div>

          <div className="space-y-1">
            <label htmlFor="new-proj-notes" className="block text-fg-primary font-medium">
              Notes (Optional — Do Not Store Credentials)
            </label>
            <textarea
              id="new-proj-notes"
              rows={2}
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="Purpose, authorization scope, or version notes..."
              className="w-full p-2 bg-app border border-border-subtle text-fg-primary resize-none focus:border-accent focus:outline-none"
            />
          </div>

          <div className="flex items-center gap-2 text-[11px] text-fg-muted bg-panel-primary border border-border-subtle p-2.5">
            <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
            <span>
              Project metadata is stored in an isolated `.antibits` manifest. Original files are SHA-256 fingerprinted read-only and never modified or executed.
            </span>
          </div>

          <div className="flex items-center justify-end gap-2 pt-2 border-t border-border-subtle">
            <button
              type="button"
              onClick={close}
              className="px-3 py-1.5 border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={loading || !projectName.trim()}
              className="px-4 py-1.5 bg-accent text-white font-medium hover:opacity-90 disabled:opacity-40"
            >
              {loading ? "Creating..." : "Create Project"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
