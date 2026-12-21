import { useCallback, useEffect, useState } from "react";
import {
  ArrowRight,
  Clock,
  FilePlus2,
  FolderInput,
  FolderOpen,
  ShieldCheck,
  Trash2,
  Upload,
  Wrench,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useProjectStore } from "@/stores/projectStore";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { StatusPill } from "@/components/common/StatusPill";
import { AntibitsLogo } from "@/components/common/AntibitsLogo";

const SUPPORTED_BADGES = [
  "EXE",
  "DLL",
  "Application Directories",
  ".antibits Projects",
  "Dev Project Files",
];

export function HomeView() {
  const inspectPath = useWorkspaceStore((s) => s.inspectPath);
  const inspectingPath = useWorkspaceStore((s) => s.inspectingPath);
  const importError = useWorkspaceStore((s) => s.importError);
  const clearImportError = useWorkspaceStore((s) => s.clearImportError);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const setActiveActivity = useWorkspaceStore((s) => s.setActiveActivity);
  const metadata = useWorkspaceStore((s) => s.metadata);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const recentProjects = useProjectStore((s) => s.recentProjects);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const openProject = useProjectStore((s) => s.openProject);
  const removeRecentProject = useProjectStore((s) => s.removeRecentProject);
  const projectError = useProjectStore((s) => s.error);
  const clearProjectError = useProjectStore((s) => s.clearError);

  const [manualPath, setManualPath] = useState("");
  const [isDragOver, setIsDragOver] = useState(false);

  const handleOpenSelectedPath = useCallback(
    async (rawPath: string) => {
      if (rawPath.trim().toLowerCase().endsWith(".antibits")) {
        const loaded = await openProject(rawPath);
        if (loaded) {
          setActiveActivity("explorer");
          openTab("project-overview");
          void refreshLogs();
        }
        return;
      }
      await inspectPath(rawPath);
    },
    [inspectPath, openProject, openTab, refreshLogs, setActiveActivity]
  );

  // Native Tauri 2 OS file/folder drag-and-drop listener (delivers verified absolute paths)
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void ipc
      .listenNativeDragDrop((ev) => {
        if (ev.type === "over") {
          setIsDragOver(true);
        } else if (ev.type === "leave") {
          setIsDragOver(false);
        } else if (ev.type === "drop") {
          setIsDragOver(false);
          const firstPath = ev.paths[0];
          if (firstPath) {
            setManualPath(firstPath);
            void handleOpenSelectedPath(firstPath);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      unlisten?.();
    };
  }, [handleOpenSelectedPath]);

  const handleBrowse = async (directory: boolean) => {
    const selected = await ipc.browseFileOrFolder(directory);
    if (selected) {
      setManualPath(selected);
      await handleOpenSelectedPath(selected);
    }
  };

  const handleOpenProjectBrowse = async () => {
    const selected = await ipc.browseAntibitsProject();
    if (selected) {
      const loaded = await openProject(selected);
      if (loaded) {
        setActiveActivity("explorer");
        openTab("project-overview");
        void refreshLogs();
      }
    }
  };

  const handleManualInspect = async (e: React.FormEvent) => {
    e.preventDefault();
    await handleOpenSelectedPath(manualPath);
  };

  const handleDrop = async (e: React.DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragOver(false);

    const textPath = e.dataTransfer.getData("text/plain")?.trim();
    if (textPath) {
      setManualPath(textPath);
      await handleOpenSelectedPath(textPath);
      return;
    }

    const file = e.dataTransfer.files?.[0] as (File & { path?: string }) | undefined;
    if (file?.path) {
      setManualPath(file.path);
      await handleOpenSelectedPath(file.path);
    } else if (file?.name) {
      setManualPath(file.name);
      await handleOpenSelectedPath(file.name);
    }
  };

  return (
    <div className="h-full overflow-y-auto p-6 md:p-8">
      <div className="max-w-4xl mx-auto space-y-6">
        {/* Header */}
        <div className="flex flex-wrap items-end justify-between gap-4 border-b border-border-subtle pb-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2.5">
              <AntibitsLogo variant="compact" size={22} />
              <StatusPill variant="accent">v{metadata?.version ?? "0.1.0"}</StatusPill>
              <StatusPill variant="neutral">By PeerG · AGPL-3.0</StatusPill>
            </div>
            <p className="text-app text-fg-secondary">
              Local-first Windows 11 workstation for authorized software analysis, offline binary diagnostics, environment management, and clean-room engineering.
            </p>
          </div>
          <div className="inline-flex items-center gap-1.5 text-[11px] font-mono text-fg-muted">
            <ShieldCheck className="h-3.5 w-3.5 text-status-success" />
            Read-only import validation · Never auto-executes binaries
          </div>
        </div>

        {/* Primary Actions Strip (Container-Responsive) */}
        <div className="grid grid-cols-[repeat(auto-fit,minmax(120px,1fr))] gap-2">
          <button
            type="button"
            onClick={() => openNewProjectDialog()}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-accent/50 text-left transition-colors duration-fast"
          >
            <FilePlus2 className="h-4 w-4 text-accent" />
            <span className="text-secondary font-medium text-fg-primary">New Project</span>
          </button>

          <button
            type="button"
            onClick={() => void handleOpenProjectBrowse()}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-fg-muted/40 text-left transition-colors duration-fast"
          >
            <FolderOpen className="h-4 w-4 text-fg-secondary" />
            <span className="text-secondary font-medium text-fg-primary">Open Project</span>
          </button>

          <button
            type="button"
            onClick={() => void handleBrowse(false)}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-fg-muted/40 text-left transition-colors duration-fast"
          >
            <Upload className="h-4 w-4 text-fg-secondary" />
            <span className="text-secondary font-medium text-fg-primary">Import File</span>
          </button>

          <button
            type="button"
            onClick={() => void handleBrowse(true)}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-fg-muted/40 text-left transition-colors duration-fast"
          >
            <FolderInput className="h-4 w-4 text-fg-secondary" />
            <span className="text-secondary font-medium text-fg-primary">Import Folder</span>
          </button>

          <button
            type="button"
            onClick={() => {
              if (recentProjects[0]) {
                void openProject(recentProjects[0].manifestPath).then((loaded) => {
                  if (loaded) {
                    setActiveActivity("explorer");
                    openTab("project-overview");
                  }
                });
              } else {
                openTab("project-overview");
              }
            }}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-fg-muted/40 text-left transition-colors duration-fast"
          >
            <Clock className="h-4 w-4 text-fg-secondary" />
            <span className="text-secondary font-medium text-fg-primary">Open Recent</span>
          </button>

          <button
            type="button"
            onClick={() => openTab("tool-manager")}
            className="flex flex-col items-start gap-1.5 p-3 bg-panel-secondary border border-border-subtle hover:bg-hover hover:border-fg-muted/40 text-left transition-colors duration-fast"
          >
            <Wrench className="h-4 w-4 text-fg-secondary" />
            <span className="text-secondary font-medium text-fg-primary">Manage Environment</span>
          </button>
        </div>

        {/* Central Drag-and-Drop Area (Section 10) */}
        <div
          onDragOver={(e) => {
            e.preventDefault();
            setIsDragOver(true);
          }}
          onDragLeave={() => setIsDragOver(false)}
          onDrop={(e) => void handleDrop(e)}
          className={`border border-dashed p-8 text-center transition-colors duration-ui ${
            isDragOver
              ? "border-accent bg-accent-muted"
              : "border-border-subtle bg-panel-secondary/50 hover:border-fg-muted/50"
          }`}
        >
          <div className="max-w-lg mx-auto space-y-3">
            <div className="h-10 w-10 mx-auto flex items-center justify-center border border-border-subtle bg-panel-primary text-accent">
              <Upload className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-section font-medium text-fg-primary">
                Drop a file or folder to begin
              </h2>
              <p className="text-secondary text-fg-muted mt-0.5">
                Or browse your computer — original files are never modified or executed on import.
              </p>
            </div>
            <div className="flex flex-wrap items-center justify-center gap-2 pt-1">
              <button
                type="button"
                onClick={() => void handleBrowse(false)}
                className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 transition-opacity duration-fast"
              >
                Browse File
              </button>
              <button
                type="button"
                onClick={() => void handleBrowse(true)}
                className="px-3.5 py-1.5 bg-panel-elevated border border-border-subtle text-fg-primary text-secondary hover:bg-hover transition-colors duration-fast"
              >
                Browse Folder
              </button>
            </div>
            <div className="flex flex-wrap items-center justify-center gap-1.5 pt-2">
              {SUPPORTED_BADGES.map((label) => (
                <span
                  key={label}
                  className="font-mono text-[10px] px-1.5 py-0.5 bg-panel-primary border border-border-subtle text-fg-muted"
                >
                  {label}
                </span>
              ))}
            </div>
          </div>
        </div>

        {/* Manually Editable Path Validation Field */}
        <form
          onSubmit={(e) => void handleManualInspect(e)}
          className="p-4 bg-panel-secondary border border-border-subtle space-y-2.5"
        >
          <div className="flex items-center justify-between">
            <label htmlFor="manual-import-path" className="text-secondary font-medium text-fg-primary">
              Validate Local Path (Read-Only)
            </label>
            <span className="text-[11px] text-fg-muted">
              Supports spaces, Unicode, long paths, `.antibits`, and read-only locations
            </span>
          </div>
          <div className="flex gap-2">
            <input
              id="manual-import-path"
              type="text"
              value={manualPath}
              onChange={(e) => setManualPath(e.target.value)}
              placeholder="e.g., C:\Workspace\sample.dll or C:\Projects\MyApp"
              className="flex-1 h-8 px-3 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
            />
            <button
              type="submit"
              disabled={inspectingPath}
              className="inline-flex items-center gap-1.5 h-8 px-4 bg-panel-elevated border border-border-subtle text-secondary text-fg-primary hover:bg-hover hover:border-accent/60 disabled:opacity-50 transition-colors duration-fast"
            >
              <span>{inspectingPath ? "Validating..." : "Inspect Path"}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </form>

        {importError && (
          <ErrorBanner
            error={importError}
            onRetry={() => void inspectPath(manualPath)}
            onDismiss={clearImportError}
          />
        )}
        {projectError && <ErrorBanner error={projectError} onDismiss={clearProjectError} />}

        {/* Recent Projects + Workspace Guarantees */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2.5">
            <div className="flex items-center justify-between">
              <h3 className="text-section font-medium text-fg-primary">Recent Projects</h3>
              <span className="font-mono text-[11px] text-fg-muted">{recentProjects.length}</span>
            </div>
            {recentProjects.length === 0 ? (
              <p className="text-secondary text-fg-muted py-2">
                No recent `.antibits` projects yet. Click New Project or inspect a file above to create one.
              </p>
            ) : (
              <ul className="divide-y divide-border-subtle">
                {recentProjects.slice(0, 5).map((rp) => (
                  <li key={rp.manifestPath} className="py-2 flex items-center justify-between gap-2">
                    <button
                      type="button"
                      onClick={async () => {
                        const loaded = await openProject(rp.manifestPath);
                        if (loaded) {
                          setActiveActivity("explorer");
                          openTab("project-overview");
                          void refreshLogs();
                        }
                      }}
                      className="min-w-0 text-left hover:text-accent transition-colors duration-fast"
                    >
                      <div className="flex items-center gap-1.5">
                        <span className="text-secondary font-medium text-fg-primary truncate">
                          {rp.name}
                        </span>
                        {!rp.manifestExists && <StatusPill variant="error">Missing</StatusPill>}
                      </div>
                      <div className="font-mono text-[10px] text-fg-muted truncate" title={rp.manifestPath}>
                        {rp.inputType} · {rp.manifestPath}
                      </div>
                    </button>
                    <button
                      type="button"
                      onClick={() => void removeRecentProject(rp.manifestPath)}
                      aria-label={`Remove ${rp.name} from recent projects`}
                      title="Remove from Recent list (manifest preserved)"
                      className="p-1 text-fg-muted hover:text-status-error shrink-0"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>

          <div className="p-4 bg-panel-secondary border border-border-subtle space-y-2.5">
            <div className="flex items-center justify-between">
              <h3 className="text-section font-medium text-fg-primary">Project & Import Guarantees</h3>
              <StatusPill variant="success">Active</StatusPill>
            </div>
            <ul className="space-y-1.5 text-secondary text-fg-secondary">
              <li>• Dedicated `.antibits` v1 manifests with atomic disk writes.</li>
              <li>• Real SHA-256 input fingerprinting detects external changes.</li>
              <li>• Asynchronous, cancellable directory enumeration in Explorer.</li>
              <li>• Original source binaries and folders are never altered or executed.</li>
            </ul>
          </div>
        </div>
      </div>
    </div>
  );
}
