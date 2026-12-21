import { useState } from "react";
import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  File,
  FileCode2,
  Folder,
  FolderOpen,
  FolderPlus,
  Layers,
  Loader2,
  Plus,
  RefreshCw,
  Save,
  X,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { FIXTURE_EXPLORER_SECTIONS, FIXTURE_PROJECT } from "@/features/dashboard/devFixtures";

const TREE_PAGE_SIZE = 80;

export function ProjectExplorer() {
  const activeProject = useProjectStore((s) => s.activeProject);
  const dirty = useProjectStore((s) => s.dirty);
  const directoryTrees = useProjectStore((s) => s.directoryTrees);
  const enumeratingDir = useProjectStore((s) => s.enumeratingDir);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const openProject = useProjectStore((s) => s.openProject);
  const saveActiveProject = useProjectStore((s) => s.saveActiveProject);
  const addInputToActiveProject = useProjectStore((s) => s.addInputToActiveProject);
  const setSelectedInputId = useProjectStore((s) => s.setSelectedInputId);
  const enumerateDirectory = useProjectStore((s) => s.enumerateDirectory);
  const cancelDirectoryEnumeration = useProjectStore((s) => s.cancelDirectoryEnumeration);
  const openSafeTextPreview = useProjectStore((s) => s.openSafeTextPreview);

  const openTab = useWorkspaceStore((s) => s.openTab);
  const devFixturesEnabled = useWorkspaceStore((s) => s.devFixturesEnabled);
  const toggleDevFixtures = useWorkspaceStore((s) => s.toggleDevFixtures);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);

  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [expandedDirs, setExpandedDirs] = useState<Record<string, boolean>>({});
  const [visibleLimit, setVisibleLimit] = useState<Record<string, number>>({});

  const toggleSection = (key: string) =>
    setCollapsed((prev) => ({ ...prev, [key]: !prev[key] }));

  const handleOpenProjectBrowse = async () => {
    const selected = await ipc.browseAntibitsProject();
    if (selected) {
      const loaded = await openProject(selected);
      if (loaded) {
        openTab("project-overview");
        void refreshLogs();
      }
    }
  };

  const handleAddInputBrowse = async (directory: boolean) => {
    const selected = await ipc.browseFileOrFolder(directory);
    if (selected) {
      const ok = await addInputToActiveProject(selected);
      if (ok) void refreshLogs();
    }
  };

  const handleToggleDirTree = async (rootPath: string) => {
    const nextOpen = !expandedDirs[rootPath];
    setExpandedDirs((prev) => ({ ...prev, [rootPath]: nextOpen }));
    if (nextOpen && !directoryTrees[rootPath]) {
      await enumerateDirectory(rootPath);
    }
  };

  const handleOpenTreeEntry = async (entryPath: string, fileName: string, isDir: boolean) => {
    if (isDir) return;
    const ok = await openSafeTextPreview(entryPath);
    if (ok) {
      openTab("code-viewer", { title: fileName });
    } else {
      openTab("code-viewer", { title: fileName });
    }
  };

  if (!activeProject && !devFixturesEnabled) {
    return (
      <div className="p-2.5 border border-border-subtle bg-panel-primary space-y-2">
        <div className="text-fg-primary font-medium">No Active Project</div>
        <p className="text-[12px] text-fg-muted leading-relaxed">
          Create a new `.antibits` project or open an existing manifest to inspect inputs, directory trees, and artifacts.
        </p>
        <div className="flex flex-col gap-1.5 pt-1">
          <button
            type="button"
            onClick={() => openNewProjectDialog()}
            className="px-2.5 py-1.5 bg-accent text-white text-center hover:opacity-90 transition-opacity duration-fast"
          >
            New Project...
          </button>
          <button
            type="button"
            onClick={() => void handleOpenProjectBrowse()}
            className="px-2.5 py-1.5 border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover"
          >
            Open Project (.antibits)...
          </button>
          <button
            type="button"
            onClick={toggleDevFixtures}
            className="px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-fg-muted hover:text-fg-primary hover:bg-hover text-[11px]"
          >
            Preview Sample Tree (Fixture)
          </button>
        </div>
      </div>
    );
  }

  if (!activeProject && devFixturesEnabled) {
    return (
      <div className="space-y-2">
        <div className="p-2 bg-panel-primary border border-status-warning/30 space-y-1">
          <div className="flex items-center justify-between">
            <span className="font-mono text-[11px] text-fg-primary truncate">
              {FIXTURE_PROJECT.name}
            </span>
            <StatusPill variant="fixture">Fixture</StatusPill>
          </div>
          <div className="text-[11px] text-fg-muted truncate">{FIXTURE_PROJECT.manifestFile}</div>
        </div>
        {FIXTURE_EXPLORER_SECTIONS.map((sec) => {
          const isCol = Boolean(collapsed[sec.id]);
          return (
            <div key={sec.id}>
              <button
                type="button"
                onClick={() => toggleSection(sec.id)}
                className="w-full flex items-center gap-1.5 px-1.5 py-1 text-[11px] uppercase tracking-wider text-fg-muted hover:text-fg-primary"
              >
                {isCol ? <ChevronRight className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
                {sec.label}
              </button>
              {!isCol && (
                <div className="pl-3 space-y-0.5 mt-0.5">
                  {sec.items.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      onClick={() => openTab(item.tab)}
                      className="w-full flex items-center justify-between gap-2 px-2 py-1 text-left text-fg-secondary hover:bg-hover hover:text-fg-primary"
                    >
                      <span className="inline-flex items-center gap-1.5 truncate">
                        <FileCode2 className="h-3.5 w-3.5 text-fg-muted shrink-0" />
                        <span className="truncate">{item.name}</span>
                      </span>
                      <span className="text-[10px] font-mono text-fg-muted shrink-0">{item.meta}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </div>
    );
  }

  const manifest = activeProject!.manifest;

  return (
    <div className="space-y-2.5">
      {/* Active Project Header */}
      <div className="p-2 bg-panel-primary border border-border-subtle space-y-1.5">
        <div className="flex items-center justify-between gap-1.5">
          <button
            type="button"
            onClick={() => openTab("project-overview")}
            className="flex items-center gap-1.5 text-left min-w-0 hover:text-accent transition-colors duration-fast"
          >
            <Layers className="h-3.5 w-3.5 text-accent shrink-0" />
            <span className="font-semibold text-fg-primary truncate">{manifest.projectName}</span>
            {dirty && <span className="h-1.5 w-1.5 rounded-full bg-accent shrink-0" title="Unsaved changes" />}
          </button>
          <div className="flex items-center gap-0.5 shrink-0">
            <button
              type="button"
              onClick={() => void handleAddInputBrowse(false)}
              title="Add File (Read-Only)"
              aria-label="Add File to Project"
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => void handleAddInputBrowse(true)}
              title="Add Folder (Read-Only)"
              aria-label="Add Folder to Project"
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <FolderPlus className="h-3.5 w-3.5" />
            </button>
            {dirty && (
              <button
                type="button"
                onClick={() => void saveActiveProject()}
                title="Save Project"
                aria-label="Save Project"
                className="p-1 text-accent hover:bg-hover"
              >
                <Save className="h-3.5 w-3.5" />
              </button>
            )}
          </div>
        </div>
        <div className="font-mono text-[10px] text-fg-muted truncate" title={activeProject!.manifestPath}>
          Schema v{manifest.schemaVersion} · {manifest.inputs.length} input(s)
        </div>
      </div>

      {/* Imported Files & Source Directories */}
      <div>
        <button
          type="button"
          onClick={() => toggleSection("inputs")}
          className="w-full flex items-center justify-between px-1.5 py-1 text-[11px] uppercase tracking-wider text-fg-muted hover:text-fg-primary"
        >
          <span className="inline-flex items-center gap-1">
            {collapsed.inputs ? <ChevronRight className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
            Imported Inputs ({manifest.inputs.length})
          </span>
        </button>

        {!collapsed.inputs && (
          <div className="space-y-0.5 mt-0.5">
            {manifest.inputs.length === 0 ? (
              <div className="px-3 py-1.5 text-[11px] text-fg-muted">
                No inputs yet. Use + above or Home dropzone.
              </div>
            ) : (
              manifest.inputs.map((inp) => {
                const dirOpen = Boolean(expandedDirs[inp.normalizedPath]);
                const tree = directoryTrees[inp.normalizedPath];
                const isScanningThis = enumeratingDir === inp.normalizedPath;
                const cap = visibleLimit[inp.normalizedPath] ?? TREE_PAGE_SIZE;

                return (
                  <div key={inp.id}>
                    <div className="flex items-center gap-1 px-1.5 py-1 hover:bg-hover group">
                      {inp.isDirectory ? (
                        <button
                          type="button"
                          onClick={() => void handleToggleDirTree(inp.normalizedPath)}
                          aria-label={`Toggle directory ${inp.fileName}`}
                          className="p-0.5 text-fg-muted hover:text-fg-primary shrink-0"
                        >
                          {dirOpen ? (
                            <ChevronDown className="h-3 w-3" />
                          ) : (
                            <ChevronRight className="h-3 w-3" />
                          )}
                        </button>
                      ) : (
                        <span className="w-4 shrink-0" />
                      )}

                      <button
                        type="button"
                        onClick={() => {
                          setSelectedInputId(inp.id);
                          openTab("file-info", { title: inp.fileName });
                        }}
                        className="flex-1 flex items-center justify-between gap-1.5 text-left min-w-0"
                      >
                        <span className="inline-flex items-center gap-1.5 min-w-0">
                          {inp.isDirectory ? (
                            dirOpen ? (
                              <FolderOpen className="h-3.5 w-3.5 text-accent shrink-0" />
                            ) : (
                              <Folder className="h-3.5 w-3.5 text-accent shrink-0" />
                            )
                          ) : (
                            <FileCode2 className="h-3.5 w-3.5 text-fg-secondary shrink-0" />
                          )}
                          <span className="truncate text-fg-primary">{inp.fileName}</span>
                        </span>

                        {inp.status === "missing" && (
                          <AlertTriangle
                            className="h-3 w-3 text-status-error shrink-0"
                            aria-label="Missing input"
                          />
                        )}
                        {inp.status === "changed" && (
                          <span
                            className="h-2 w-2 rounded-full bg-status-warning shrink-0"
                            title="File changed on disk since last session"
                          />
                        )}
                      </button>
                    </div>

                    {/* Asynchronous bounded directory tree */}
                    {inp.isDirectory && dirOpen && (
                      <div className="pl-5 border-l border-border-subtle/70 ml-3 my-0.5 space-y-0.5">
                        {isScanningThis ? (
                          <div className="flex items-center justify-between px-2 py-1 text-[11px] text-fg-muted">
                            <span className="inline-flex items-center gap-1.5">
                              <Loader2 className="h-3 w-3 animate-spin text-accent" />
                              Enumerating...
                            </span>
                            <button
                              type="button"
                              onClick={() => void cancelDirectoryEnumeration()}
                              className="text-status-error hover:underline inline-flex items-center gap-0.5"
                            >
                              <X className="h-3 w-3" />
                              Cancel
                            </button>
                          </div>
                        ) : tree ? (
                          <>
                            <div className="flex items-center justify-between px-2 py-0.5 text-[10px] font-mono text-fg-muted">
                              <span>
                                {tree.entries.length} items{tree.truncated ? ` (limit ${tree.limit})` : ""}
                                {tree.cancelled ? " · cancelled" : ""}
                              </span>
                              <button
                                type="button"
                                onClick={() => void enumerateDirectory(inp.normalizedPath)}
                                title="Refresh directory listing"
                                className="hover:text-fg-primary"
                              >
                                <RefreshCw className="h-2.5 w-2.5" />
                              </button>
                            </div>
                            {tree.entries.length === 0 ? (
                              <div className="px-2 py-1 text-[11px] text-fg-muted">Empty directory</div>
                            ) : (
                              <>
                                {tree.entries.slice(0, cap).map((entry) => (
                                  <button
                                    key={entry.path}
                                    type="button"
                                    onClick={() =>
                                      void handleOpenTreeEntry(entry.path, entry.name, entry.isDirectory)
                                    }
                                    style={{ paddingLeft: `${Math.min(entry.depth - 1, 4) * 10 + 6}px` }}
                                    className="w-full flex items-center gap-1.5 pr-2 py-0.5 text-left text-[12px] text-fg-secondary hover:bg-hover hover:text-fg-primary truncate"
                                    title={entry.path}
                                  >
                                    {entry.isDirectory ? (
                                      <Folder className="h-3 w-3 text-fg-muted shrink-0" />
                                    ) : (
                                      <File className="h-3 w-3 text-fg-muted shrink-0" />
                                    )}
                                    <span className="truncate">{entry.name}</span>
                                  </button>
                                ))}
                                {tree.entries.length > cap && (
                                  <button
                                    type="button"
                                    onClick={() =>
                                      setVisibleLimit((prev) => ({
                                        ...prev,
                                        [inp.normalizedPath]: cap + TREE_PAGE_SIZE,
                                      }))
                                    }
                                    className="w-full px-2 py-1 text-left text-[11px] text-accent hover:underline"
                                  >
                                    Show more ({tree.entries.length - cap} remaining)...
                                  </button>
                                )}
                              </>
                            )}
                          </>
                        ) : null}
                      </div>
                    )}
                  </div>
                );
              })
            )}
          </div>
        )}
      </div>

      {/* Artifacts, Reports, Checkpoints (Section 08 Explorer Categories) */}
      {(
        [
          { key: "artifacts", label: `Project Artifacts (${manifest.artifacts.length})`, empty: "No generated artifacts yet (Phase 4)." },
          { key: "reports", label: `Reports (${manifest.reports.length})`, empty: "No reports linked yet (Phase 4)." },
          { key: "checkpoints", label: `Checkpoints (${manifest.checkpoints.length})`, empty: "No saved checkpoints yet (Phase 5)." },
        ] as const
      ).map((sec) => (
        <div key={sec.key}>
          <button
            type="button"
            onClick={() => toggleSection(sec.key)}
            className="w-full flex items-center gap-1 px-1.5 py-1 text-[11px] uppercase tracking-wider text-fg-muted hover:text-fg-primary"
          >
            {collapsed[sec.key] ? (
              <ChevronRight className="h-3.5 w-3.5" />
            ) : (
              <ChevronDown className="h-3.5 w-3.5" />
            )}
            {sec.label}
          </button>
          {!collapsed[sec.key] && (
            <div className="px-3 py-1 text-[11px] text-fg-muted">{sec.empty}</div>
          )}
        </div>
      ))}
    </div>
  );
}
