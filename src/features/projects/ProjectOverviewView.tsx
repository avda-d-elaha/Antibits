import { useState } from "react";
import {
  AlertTriangle,
  Copy,
  Download,
  Edit3,
  FilePlus2,
  FolderInput,
  FolderOpen,
  Layers,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { StatusPill } from "@/components/common/StatusPill";
import { formatStorageBytes } from "@/features/tool-manager/toolFormatters";

export function ProjectOverviewView() {
  const activeProject = useProjectStore((s) => s.activeProject);
  const dirty = useProjectStore((s) => s.dirty);
  const loading = useProjectStore((s) => s.loading);
  const error = useProjectStore((s) => s.error);
  const clearError = useProjectStore((s) => s.clearError);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const openProject = useProjectStore((s) => s.openProject);
  const saveActiveProject = useProjectStore((s) => s.saveActiveProject);
  const saveActiveProjectAs = useProjectStore((s) => s.saveActiveProjectAs);
  const renameActiveProject = useProjectStore((s) => s.renameActiveProject);
  const duplicateActiveProjectConfig = useProjectStore((s) => s.duplicateActiveProjectConfig);
  const exportActiveProjectMetadata = useProjectStore((s) => s.exportActiveProjectMetadata);
  const closeActiveProject = useProjectStore((s) => s.closeActiveProject);
  const updateProjectConfiguration = useProjectStore((s) => s.updateProjectConfiguration);
  const addInputToActiveProject = useProjectStore((s) => s.addInputToActiveProject);
  const removeInputFromActiveProject = useProjectStore((s) => s.removeInputFromActiveProject);
  const relocateInputInActiveProject = useProjectStore((s) => s.relocateInputInActiveProject);
  const verifyActiveProjectInputs = useProjectStore((s) => s.verifyActiveProjectInputs);
  const setSelectedInputId = useProjectStore((s) => s.setSelectedInputId);

  const openTab = useWorkspaceStore((s) => s.openTab);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [renaming, setRenaming] = useState(false);
  const [renameDraft, setRenameDraft] = useState("");
  const [relocatingId, setRelocatingId] = useState<string | null>(null);
  const [relocatePath, setRelocatePath] = useState("");

  if (!activeProject) {
    return (
      <div className="h-full overflow-y-auto p-6 flex flex-col justify-center">
        <EmptyState
          icon={<Layers className="h-4 w-4" />}
          badge="Project Management"
          title="No Active Project Open"
          description="Create a new versioned `.antibits` project or open an existing project manifest. Project metadata is stored separately from original application files."
          actions={
            <>
              <button
                type="button"
                onClick={() => openNewProjectDialog()}
                className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
              >
                New Project...
              </button>
              <button
                type="button"
                onClick={async () => {
                  const picked = await ipc.browseAntibitsProject();
                  if (picked) {
                    await openProject(picked);
                    void refreshLogs();
                  }
                }}
                className="px-3.5 py-1.5 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
              >
                Open Project (.antibits)...
              </button>
            </>
          }
        />
      </div>
    );
  }

  const { manifest } = activeProject;

  const handleSave = async () => {
    const ok = await saveActiveProject();
    if (ok) {
      pushNotification({
        level: "success",
        title: "Project Saved",
        message: `'${manifest.projectName}' saved atomically.`,
      });
      void refreshLogs();
    }
  };

  const handleSaveAs = async () => {
    const dest = await ipc.saveFileDialog(
      "Save Antibits Project As",
      `${manifest.projectName}.antibits`,
      "Antibits Project",
      ["antibits"]
    );
    if (!dest) return;
    const ok = await saveActiveProjectAs(dest, true);
    if (ok) {
      pushNotification({
        level: "success",
        title: "Project Saved As",
        message: `Manifest written to ${dest}.`,
      });
      void refreshLogs();
    }
  };

  const handleExportMetadata = async () => {
    const dest = await ipc.saveFileDialog(
      "Export Project Metadata JSON",
      `${manifest.projectName}-metadata.json`,
      "JSON Metadata",
      ["json"]
    );
    if (!dest) return;
    const written = await exportActiveProjectMetadata(dest);
    if (written) {
      pushNotification({
        level: "success",
        title: "Metadata Exported",
        message: `Sanitized project metadata exported to ${written}.`,
      });
      void refreshLogs();
    }
  };

  const handleAddInput = async (directory: boolean) => {
    const picked = await ipc.browseFileOrFolder(directory);
    if (!picked) return;
    const ok = await addInputToActiveProject(picked);
    if (ok) {
      pushNotification({
        level: "success",
        title: "Input Added (Read-Only)",
        message: "File or directory validated and fingerprinted without execution.",
      });
      void refreshLogs();
    }
  };

  const handleRenameSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const ok = await renameActiveProject(renameDraft);
    if (ok) {
      setRenaming(false);
      pushNotification({
        level: "success",
        title: "Project Renamed",
        message: `Project renamed to '${renameDraft.trim()}'.`,
      });
      void refreshLogs();
    }
  };

  const handleDuplicate = async () => {
    const dup = await duplicateActiveProjectConfig(`${manifest.projectName} (Copy)`);
    if (dup) {
      pushNotification({
        level: "success",
        title: "Project Configuration Duplicated",
        message: `Opened cloned configuration '${dup.manifest.projectName}'.`,
      });
      void refreshLogs();
    }
  };

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="max-w-5xl mx-auto space-y-5">
        {error && <ErrorBanner error={error} onDismiss={clearError} />}

        {/* Header + Actions */}
        <div className="flex flex-wrap items-start justify-between gap-3 border-b border-border-subtle pb-4">
          <div className="space-y-1 min-w-0">
            {renaming ? (
              <form onSubmit={(e) => void handleRenameSubmit(e)} className="flex items-center gap-2">
                <input
                  type="text"
                  value={renameDraft}
                  onChange={(e) => setRenameDraft(e.target.value)}
                  aria-label="New Project Name"
                  autoFocus
                  className="h-8 px-2.5 bg-app border border-accent text-section text-fg-primary"
                />
                <button
                  type="submit"
                  className="px-3 h-8 bg-accent text-white text-secondary hover:opacity-90"
                >
                  Save Name
                </button>
                <button
                  type="button"
                  onClick={() => setRenaming(false)}
                  className="px-2.5 h-8 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary"
                >
                  Cancel
                </button>
              </form>
            ) : (
              <div className="flex flex-wrap items-center gap-2">
                <h1 className="text-page font-semibold text-fg-primary truncate">
                  {manifest.projectName}
                </h1>
                <StatusPill variant="accent">Schema v{manifest.schemaVersion}</StatusPill>
                {dirty && <StatusPill variant="warning">Unsaved</StatusPill>}
                {activeProject.migratedFromVersion != null && (
                  <StatusPill variant="info">
                    Migrated from v{activeProject.migratedFromVersion}
                  </StatusPill>
                )}
              </div>
            )}
            <p className="font-mono text-[11px] text-fg-muted break-all">
              Manifest: {activeProject.manifestPath}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              disabled={!dirty || loading}
              onClick={() => void handleSave()}
              className="inline-flex items-center gap-1 px-2.5 py-1 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
            >
              <Save className="h-3.5 w-3.5" />
              Save
            </button>
            <button
              type="button"
              onClick={() => void handleSaveAs()}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
            >
              Save As...
            </button>
            <button
              type="button"
              onClick={() => {
                setRenameDraft(manifest.projectName);
                setRenaming(true);
              }}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
            >
              <Edit3 className="h-3 w-3" />
              Rename
            </button>
            <button
              type="button"
              onClick={() => void handleDuplicate()}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
            >
              <Copy className="h-3 w-3" />
              Duplicate Config
            </button>
            <button
              type="button"
              onClick={() => void handleExportMetadata()}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
            >
              <Download className="h-3 w-3" />
              Export Metadata
            </button>
            <button
              type="button"
              onClick={closeActiveProject}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-secondary text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <X className="h-3 w-3" />
              Close
            </button>
          </div>
        </div>

        {/* Integrity Alert if any input changed or went missing since last session */}
        {(activeProject.changedInputCount > 0 || activeProject.missingInputCount > 0) && (
          <div className="p-3.5 border border-status-warning/40 bg-panel-secondary flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2 text-secondary text-status-warning">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                Input changes detected since last session: {activeProject.changedInputCount} modified on disk,{" "}
                {activeProject.missingInputCount} missing.
              </span>
            </div>
            <div className="flex items-center gap-2">
              {activeProject.changedInputCount > 0 && (
                <button
                  type="button"
                  onClick={() => void verifyActiveProjectInputs(true)}
                  className="px-2.5 py-1 border border-status-warning/50 bg-status-warning/10 text-[12px] text-status-warning hover:bg-status-warning/20"
                >
                  Accept Updated Fingerprints
                </button>
              )}
              <button
                type="button"
                onClick={() => void verifyActiveProjectInputs(false)}
                className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
              >
                <RefreshCw className="h-3 w-3" />
                Re-verify
              </button>
            </div>
          </div>
        )}

        {/* Metadata Summary Cards */}
        <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-secondary">
          <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">Project Identity</div>
            <div className="font-mono text-[11px] text-fg-primary truncate">{manifest.projectId}</div>
            <div className="text-[11px] text-fg-muted">
              Created: {new Date(manifest.createdAt).toLocaleString()}
            </div>
          </div>
          <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">Input Preservation</div>
            <div className="flex items-center gap-1.5 text-status-success font-medium">
              <ShieldCheck className="h-3.5 w-3.5" />
              Original Files Never Modified
            </div>
            <div className="text-[11px] text-fg-muted">
              Atomic `.antibits` persistence · Zero credentials stored
            </div>
          </div>
          <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">Recommended Next Action</div>
            <div className="text-[12px] text-fg-primary leading-snug">
              {activeProject.recommendedNextAction}
            </div>
          </div>
        </div>

        {/* Imported Inputs Table */}
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-section font-semibold text-fg-primary">
              Imported References ({manifest.inputs.length})
            </h2>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => void verifyActiveProjectInputs(false)}
                disabled={loading}
                className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover disabled:opacity-40"
              >
                <RefreshCw className="h-3 w-3" />
                Verify SHA-256
              </button>
              <button
                type="button"
                onClick={() => void handleAddInput(false)}
                className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
              >
                <FilePlus2 className="h-3.5 w-3.5 text-accent" />
                Add File
              </button>
              <button
                type="button"
                onClick={() => void handleAddInput(true)}
                className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
              >
                <FolderInput className="h-3.5 w-3.5 text-accent" />
                Add Folder
              </button>
            </div>
          </div>

          <div className="border border-border-subtle overflow-x-auto">
            <table className="w-full text-left border-collapse text-secondary">
              <thead>
                <tr className="bg-panel-secondary border-b border-border-subtle text-[11px] uppercase tracking-wider text-fg-muted">
                  <th className="py-2 px-3">Input</th>
                  <th className="py-2 px-3">Type</th>
                  <th className="py-2 px-3">SHA-256 Fingerprint</th>
                  <th className="py-2 px-3">Integrity</th>
                  <th className="py-2 px-3 text-right">Actions</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border-subtle">
                {manifest.inputs.length === 0 ? (
                  <tr>
                    <td colSpan={5} className="py-6 text-center text-fg-muted">
                      No files or directories imported yet. Click Add File or Add Folder above.
                    </td>
                  </tr>
                ) : (
                  manifest.inputs.map((inp) => (
                    <tr key={inp.id} className="hover:bg-hover/40">
                      <td className="py-2 px-3 max-w-[240px]">
                        <div className="font-medium text-fg-primary truncate">{inp.fileName}</div>
                        <div className="font-mono text-[10px] text-fg-muted truncate" title={inp.normalizedPath}>
                          {inp.normalizedPath}
                        </div>
                      </td>
                      <td className="py-2 px-3 font-mono text-[11px] text-fg-secondary whitespace-nowrap">
                        {inp.inputKind} · {inp.isDirectory ? "Dir" : formatStorageBytes(inp.sizeBytes)}
                      </td>
                      <td className="py-2 px-3 font-mono text-[11px] text-fg-muted whitespace-nowrap">
                        {inp.fingerprintSha256
                          ? `${inp.fingerprintSha256.slice(0, 14)}…`
                          : "Directory"}
                      </td>
                      <td className="py-2 px-3 whitespace-nowrap">
                        <StatusPill
                          variant={
                            inp.status === "ok"
                              ? "success"
                              : inp.status === "changed"
                                ? "warning"
                                : "error"
                          }
                        >
                          {inp.status === "ok"
                            ? "Verified OK"
                            : inp.status === "changed"
                              ? "Changed on Disk"
                              : "Missing"}
                        </StatusPill>
                      </td>
                      <td className="py-2 px-3 text-right whitespace-nowrap space-x-2">
                        {inp.status === "missing" && (
                          <button
                            type="button"
                            onClick={() => {
                              setRelocatingId(inp.id);
                              setRelocatePath(inp.normalizedPath);
                            }}
                            className="text-[11px] text-status-warning hover:underline"
                          >
                            Locate...
                          </button>
                        )}
                        <button
                          type="button"
                          onClick={() => {
                            setSelectedInputId(inp.id);
                            openTab("file-info", { title: inp.fileName });
                          }}
                          className="text-[11px] text-accent hover:underline"
                        >
                          Inspect
                        </button>
                        <button
                          type="button"
                          onClick={() => void removeInputFromActiveProject(inp.id)}
                          title="Remove reference from manifest (original file untouched)"
                          aria-label={`Remove ${inp.fileName}`}
                          className="inline-flex text-fg-muted hover:text-status-error align-middle"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>

          {relocatingId && (
            <div className="p-3 bg-panel-elevated border border-status-warning/50 space-y-2">
              <div className="flex items-center justify-between text-secondary">
                <span className="font-medium text-fg-primary">Locate Missing Input</span>
                <button
                  type="button"
                  onClick={() => setRelocatingId(null)}
                  className="text-fg-muted hover:text-fg-primary"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
              <div className="flex gap-2">
                <input
                  type="text"
                  value={relocatePath}
                  onChange={(e) => setRelocatePath(e.target.value)}
                  className="flex-1 h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                />
                <button
                  type="button"
                  onClick={async () => {
                    const picked = await ipc.browseFileOrFolder(false);
                    if (picked) setRelocatePath(picked);
                  }}
                  className="px-3 h-8 border border-border-subtle bg-panel-secondary text-secondary text-fg-primary hover:bg-hover"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const ok = await relocateInputInActiveProject(relocatingId, relocatePath);
                    if (ok) {
                      setRelocatingId(null);
                      void refreshLogs();
                    }
                  }}
                  className="px-3 h-8 bg-accent text-white text-secondary hover:opacity-90"
                >
                  Update & Verify
                </button>
              </div>
            </div>
          )}
        </div>

        {/* Available Workflows + Configuration Editor */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2">
            <h3 className="text-section font-medium text-fg-primary">Available Workflows</h3>
            {activeProject.recommendedWorkflows.length === 0 ? (
              <p className="text-secondary text-fg-muted">
                Import a binary or directory to determine available analysis and build workflows.
              </p>
            ) : (
              <ul className="space-y-1.5 text-secondary text-fg-secondary">
                {activeProject.recommendedWorkflows.map((wf) => (
                  <li key={wf}>• {wf}</li>
                ))}
              </ul>
            )}
          </div>

          <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2.5 text-secondary">
            <h3 className="text-section font-medium text-fg-primary">Project Configuration</h3>
            <div className="space-y-1">
              <label htmlFor="proj-env-select" className="text-[11px] text-fg-muted block">
                Selected Environment
              </label>
              <select
                id="proj-env-select"
                value={manifest.configuration.selectedEnvironment}
                onChange={(e) =>
                  updateProjectConfiguration({ selectedEnvironment: e.target.value })
                }
                className="w-full h-8 px-2.5 bg-app border border-border-subtle text-fg-primary"
              >
                <option value="Windows 11 x64 + WSL2 Ubuntu">Windows 11 x64 + WSL2 Ubuntu</option>
                <option value="Windows 11 x64 Host Only">Windows 11 x64 Host Only</option>
                <option value="Windows Sandbox Isolated">Windows Sandbox Isolated</option>
              </select>
            </div>
            <div className="space-y-1">
              <label htmlFor="proj-notes-area" className="text-[11px] text-fg-muted block">
                Notes (Credentials are blocked from saving)
              </label>
              <textarea
                id="proj-notes-area"
                rows={3}
                value={manifest.configuration.notes}
                onChange={(e) => updateProjectConfiguration({ notes: e.target.value })}
                className="w-full p-2 bg-app border border-border-subtle text-fg-primary resize-none focus:border-accent focus:outline-none"
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
