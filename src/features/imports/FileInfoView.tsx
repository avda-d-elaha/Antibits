import { AlertTriangle, FilePlus2, FileSearch, Folder, Plus, ShieldCheck } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useProjectStore } from "@/stores/projectStore";
import { EmptyState } from "@/components/feedback/EmptyState";
import { StatusPill } from "@/components/common/StatusPill";
import { BinaryMathInspector } from "@/features/analysis/BinaryMathInspector";

function formatBytes(bytes: number | null): string {
  if (bytes === null) return "Directory (non-recursive check)";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(2)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function FileInfoView() {
  const inspected = useWorkspaceStore((s) => s.activeInspectedPath);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const activeProject = useProjectStore((s) => s.activeProject);
  const selectedInputId = useProjectStore((s) => s.selectedInputId);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const addInputToActiveProject = useProjectStore((s) => s.addInputToActiveProject);

  const projectInput = activeProject?.manifest.inputs.find((i) => i.id === selectedInputId) ?? null;

  const display = projectInput
    ? {
        fileName: projectInput.fileName,
        normalizedPath: projectInput.normalizedPath,
        isDirectory: projectInput.isDirectory,
        inputKind: projectInput.inputKind,
        sizeBytes: projectInput.sizeBytes,
        readOnly: projectInput.readOnly,
        exceedsRea260Limit: projectInput.exceedsRea260Limit,
        warnings: projectInput.warnings,
        fingerprintSha256: projectInput.fingerprintSha256,
        syncStatus: projectInput.status,
        recommendedNextAction:
          activeProject?.recommendedNextAction ??
          "Input is tracked in the active project manifest.",
        fromProject: true,
      }
    : inspected
      ? {
          fileName: inspected.fileName,
          normalizedPath: inspected.normalizedPath,
          isDirectory: inspected.isDirectory,
          inputKind: inspected.inputKind,
          sizeBytes: inspected.sizeBytes,
          readOnly: inspected.readOnly,
          exceedsRea260Limit: inspected.exceedsRea260Limit,
          warnings: inspected.warnings,
          fingerprintSha256: null as string | null,
          syncStatus: null as "ok" | "changed" | "missing" | null,
          recommendedNextAction: inspected.recommendedNextAction,
          fromProject: false,
        }
      : null;

  if (!display) {
    return (
      <div className="h-full flex items-center justify-center">
        <EmptyState
          icon={<FileSearch className="h-4 w-4" />}
          title="No File or Folder Inspected"
          description="Use the Home workspace to browse, drag-and-drop, or validate a local path, or select an imported input in Project Explorer."
          actions={
            <button
              type="button"
              onClick={() => openTab("welcome")}
              className="px-3 py-1.5 bg-accent text-white text-secondary hover:opacity-90"
            >
              Open Welcome & Import
            </button>
          }
        />
      </div>
    );
  }

  return (
    <div className="h-full overflow-y-auto p-4">
      <div className="max-w-5xl mx-auto space-y-3.5">
        <div className="flex flex-wrap items-start justify-between gap-2 border-b border-border-subtle pb-3">
          <div className="space-y-1 min-w-0">
            <div className="flex items-center gap-2">
              {display.isDirectory ? (
                <Folder className="h-4 w-4 text-accent shrink-0" />
              ) : (
                <FileSearch className="h-4 w-4 text-accent shrink-0" />
              )}
              <h1 className="text-page font-semibold text-fg-primary truncate">
                {display.fileName}
              </h1>
            </div>
            <p className="font-mono text-[12px] text-fg-muted break-all">
              {display.normalizedPath}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2 shrink-0">
            <StatusPill variant="success">
              <ShieldCheck className="h-3 w-3" />
              Non-Executed
            </StatusPill>
            <StatusPill variant="info">{display.inputKind}</StatusPill>
            {display.syncStatus && (
              <StatusPill
                variant={
                  display.syncStatus === "ok"
                    ? "success"
                    : display.syncStatus === "changed"
                      ? "warning"
                      : "error"
                }
              >
                {display.syncStatus.toUpperCase()}
              </StatusPill>
            )}
          </div>
        </div>

        {/* Convert inspected file directly into a project or add to active project */}
        {!display.fromProject && (
          <div className="p-3.5 bg-panel-secondary border border-accent/40 flex flex-wrap items-center justify-between gap-3">
            <span className="text-secondary text-fg-primary">
              Ready to track this input in a versioned `.antibits` project with SHA-256 fingerprinting.
            </span>
            <div className="flex items-center gap-2">
              {activeProject && (
                <button
                  type="button"
                  onClick={async () => {
                    const ok = await addInputToActiveProject(display.normalizedPath);
                    if (ok) {
                      openTab("project-overview");
                      pushNotification({
                        level: "success",
                        title: "Added to Active Project",
                        message: `${display.fileName} linked to '${activeProject.manifest.projectName}'.`,
                      });
                      void refreshLogs();
                    }
                  }}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
                >
                  <Plus className="h-3.5 w-3.5 text-accent" />
                  Add to Active Project
                </button>
              )}
              <button
                type="button"
                onClick={() => openNewProjectDialog(display.normalizedPath)}
                className="inline-flex items-center gap-1.5 px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
              >
                <FilePlus2 className="h-3.5 w-3.5" />
                Create Project from Input
              </button>
            </div>
          </div>
        )}

        <div className="grid grid-cols-2 lg:grid-cols-4 gap-2 text-secondary">
          <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-0.5">
            <div className="text-[10px] uppercase tracking-wider text-fg-muted">
              Classification
            </div>
            <div className="font-mono text-[12px] text-fg-primary truncate">{display.inputKind}</div>
          </div>
          <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-0.5">
            <div className="text-[10px] uppercase tracking-wider text-fg-muted">Size</div>
            <div className="font-mono text-[12px] text-fg-primary truncate">{formatBytes(display.sizeBytes)}</div>
          </div>
          <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-0.5">
            <div className="text-[10px] uppercase tracking-wider text-fg-muted">
              Protection
            </div>
            <div className="font-mono text-[12px] text-fg-primary truncate">
              {display.readOnly ? "Read-Only" : "Preserved Read-Only"}
            </div>
          </div>
          <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-0.5">
            <div className="text-[10px] uppercase tracking-wider text-fg-muted">
              REA Path Check
            </div>
            <div className="font-mono text-[12px] text-fg-primary truncate">
              {display.exceedsRea260Limit
                ? `Warning: ${display.normalizedPath.length} chars`
                : `OK (${display.normalizedPath.length} chars)`}
            </div>
          </div>
        </div>

        {display.fingerprintSha256 && (
          <div className="p-3.5 bg-panel-secondary border border-border-subtle space-y-1">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">
              SHA-256 Fingerprint (Verified Read-Only)
            </div>
            <div className="font-mono text-[12px] text-fg-primary break-all">
              {display.fingerprintSha256}
            </div>
          </div>
        )}

        {display.warnings.length > 0 && (
          <div className="p-3.5 border border-status-warning/40 bg-panel-secondary space-y-1.5">
            <div className="flex items-center gap-2 text-secondary font-medium text-status-warning">
              <AlertTriangle className="h-4 w-4" />
              Advisory Notices
            </div>
            <ul className="list-disc list-inside text-secondary text-fg-secondary space-y-1">
              {display.warnings.map((w, i) => (
                <li key={i}>{w}</li>
              ))}
            </ul>
          </div>
        )}

        <div className="p-4 bg-panel-secondary border border-border-subtle space-y-1.5">
          <div className="text-[11px] uppercase tracking-wider text-fg-muted">
            Recommended Next Action
          </div>
          <p className="text-app text-fg-primary">{display.recommendedNextAction}</p>
        </div>

        {!display.isDirectory && (
          <BinaryMathInspector
            filePath={display.normalizedPath}
            fileName={display.fileName}
          />
        )}
      </div>
    </div>
  );
}
