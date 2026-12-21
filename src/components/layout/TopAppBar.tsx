import { useEffect, useRef, useState } from "react";
import {
  Columns2,
  Minimize2,
  Minus,
  PanelBottom,
  PanelLeft,
  PanelRight,
  Search,
  Square,
  X,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useProjectStore } from "@/stores/projectStore";
import { useJobStore } from "@/stores/jobStore";
import { FIXTURE_PROJECT } from "@/features/dashboard/devFixtures";
import { AntibitsLogo, GitHubMarkIcon } from "@/components/common/AntibitsLogo";

interface MenuItem {
  label: string;
  shortcut?: string;
  separator?: boolean;
  onClick?: () => void;
}

export function TopAppBar() {
  const sidebarVisible = useWorkspaceStore((s) => s.sidebarVisible);
  const assistantVisible = useWorkspaceStore((s) => s.assistantVisible);
  const bottomPanelVisible = useWorkspaceStore((s) => s.bottomPanelVisible);
  const splitViewEnabled = useWorkspaceStore((s) => s.splitViewEnabled);
  const devFixturesEnabled = useWorkspaceStore((s) => s.devFixturesEnabled);
  const activeInspectedPath = useWorkspaceStore((s) => s.activeInspectedPath);

  const toggleSidebar = useWorkspaceStore((s) => s.toggleSidebar);
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);
  const toggleBottomPanel = useWorkspaceStore((s) => s.toggleBottomPanel);
  const toggleSplitView = useWorkspaceStore((s) => s.toggleSplitView);
  const resetLayout = useWorkspaceStore((s) => s.resetLayout);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const setCommandPaletteOpen = useWorkspaceStore((s) => s.setCommandPaletteOpen);
  const setAboutDialogOpen = useWorkspaceStore((s) => s.setAboutDialogOpen);
  const toggleDevFixtures = useWorkspaceStore((s) => s.toggleDevFixtures);
  const triggerDemoErrorState = useWorkspaceStore((s) => s.triggerDemoErrorState);
  const inspectPath = useWorkspaceStore((s) => s.inspectPath);
  const reopenWizard = useDiscoveryStore((s) => s.reopenWizard);
  const runToolDiscovery = useDiscoveryStore((s) => s.runToolDiscovery);
  const activeProject = useProjectStore((s) => s.activeProject);
  const projectDirty = useProjectStore((s) => s.dirty);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const openProject = useProjectStore((s) => s.openProject);
  const saveActiveProject = useProjectStore((s) => s.saveActiveProject);
  const closeActiveProject = useProjectStore((s) => s.closeActiveProject);
  const setActiveActivity = useWorkspaceStore((s) => s.setActiveActivity);
  const requestCloseApp = useJobStore((s) => s.requestCloseApp);

  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const [maximized, setMaximized] = useState(false);
  const menuContainerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleOutside = (e: MouseEvent) => {
      if (menuContainerRef.current && !menuContainerRef.current.contains(e.target as Node)) {
        setOpenMenu(null);
      }
    };
    window.addEventListener("mousedown", handleOutside);
    return () => window.removeEventListener("mousedown", handleOutside);
  }, []);

  const handleBrowseImport = async (directory: boolean) => {
    setOpenMenu(null);
    const selected = await ipc.browseFileOrFolder(directory);
    if (selected) {
      await inspectPath(selected);
    } else {
      openTab("welcome");
    }
  };

  const menus: Record<string, MenuItem[]> = {
    File: [
      { label: "New Project...", onClick: () => openNewProjectDialog() },
      {
        label: "Open Project (.antibits)...",
        onClick: async () => {
          const picked = await ipc.browseAntibitsProject();
          if (picked) {
            const loaded = await openProject(picked);
            if (loaded) {
              setActiveActivity("explorer");
              openTab("project-overview");
            }
          }
        },
      },
      { label: "Save Project", shortcut: "Ctrl+S", onClick: () => void saveActiveProject() },
      { label: "Close Project", onClick: closeActiveProject },
      { label: "", separator: true },
      { label: "Import File (Read-Only)...", onClick: () => void handleBrowseImport(false) },
      { label: "Import Folder (Read-Only)...", onClick: () => void handleBrowseImport(true) },
      { label: "", separator: true },
      { label: "Settings", shortcut: "Ctrl+,", onClick: () => openTab("settings") },
      { label: "Exit Antibits", shortcut: "Alt+F4", onClick: () => void requestCloseApp() },
    ],
    Edit: [
      { label: "Command Palette...", shortcut: "Ctrl+K", onClick: () => setCommandPaletteOpen(true) },
      { label: "Preferences", shortcut: "Ctrl+,", onClick: () => openTab("settings") },
    ],
    View: [
      { label: sidebarVisible ? "Hide Left Sidebar" : "Show Left Sidebar", shortcut: "Ctrl+B", onClick: toggleSidebar },
      { label: bottomPanelVisible ? "Hide Bottom Panel" : "Show Bottom Panel", shortcut: "Ctrl+J", onClick: toggleBottomPanel },
      { label: assistantVisible ? "Hide AI Assistant" : "Show AI Assistant", shortcut: "Ctrl+Alt+A", onClick: toggleAssistant },
      { label: splitViewEnabled ? "Close Split View" : "Split Editor Right", shortcut: "Ctrl+\\", onClick: toggleSplitView },
      { label: "", separator: true },
      { label: "Reset Workspace Layout", onClick: resetLayout },
    ],
    Project: [
      { label: "Project Overview", onClick: () => openTab("project-overview") },
      { label: "Execution Plan", onClick: () => openTab("execution-plan") },
      { label: "Operation Progress", onClick: () => openTab("operation-progress") },
      { label: "Reports", onClick: () => openTab("reports") },
    ],
    Tools: [
      { label: "Open Tool Manager", onClick: () => openTab("tool-manager") },
      { label: "Run First-Launch Setup Wizard", onClick: () => void reopenWizard() },
      {
        label: "Rescan Environment & Tools",
        onClick: () => {
          openTab("tool-manager");
          void runToolDiscovery();
        },
      },
      { label: "Code & Artifact Viewer", onClick: () => openTab("code-viewer") },
      ...(import.meta.env.DEV
        ? [
            { label: "", separator: true },
            {
              label: devFixturesEnabled
                ? "Disable Dev Fixture Previews"
                : "Enable Dev Fixture Previews",
              onClick: toggleDevFixtures,
            },
            { label: "Preview Error Banner State", onClick: triggerDemoErrorState },
          ]
        : []),
    ],
    Help: [
      { label: "Workspace Overview", onClick: () => openTab("project-overview") },
      { label: "GitHub Repository (PeerG)", onClick: () => void ipc.openGithubRepository() },
      { label: "About Antibits", onClick: () => setAboutDialogOpen(true) },
    ],
  };

  const projectBadgeText = activeProject
    ? `${activeProject.manifest.projectName}${projectDirty ? " *" : ""}`
    : devFixturesEnabled
      ? `${FIXTURE_PROJECT.name} [DEV FIXTURE]`
      : activeInspectedPath
        ? `Inspected: ${activeInspectedPath.fileName}`
        : "No Active Project";

  return (
    <header
      className="h-[var(--height-topbar)] bg-activity border-b border-border-subtle flex items-center justify-between select-none shrink-0 z-30"
      data-tauri-drag-region
    >
      {/* Left: Antibits brand logo + Menu bar */}
      <div className="flex items-center h-full min-w-0" ref={menuContainerRef}>
        <div
          className="flex items-center gap-2 pl-3 pr-3 h-full border-r border-border-subtle shrink-0"
          data-tauri-drag-region
        >
          <AntibitsLogo variant="compact" />
          <span className="font-mono text-[10px] text-fg-muted px-1 py-0.5 bg-panel-primary border border-border-subtle">
            0.1.0
          </span>
        </div>

        <nav className="flex items-center h-full pl-1" aria-label="Application menu">
          {Object.entries(menus).map(([menuName, items]) => (
            <div key={menuName} className="relative h-full flex items-center">
              <button
                type="button"
                onClick={() => setOpenMenu((cur) => (cur === menuName ? null : menuName))}
                onMouseEnter={() => {
                  if (openMenu && openMenu !== menuName) setOpenMenu(menuName);
                }}
                aria-expanded={openMenu === menuName}
                className={`px-2.5 h-7 text-secondary rounded-sm transition-colors duration-fast ${
                  openMenu === menuName
                    ? "bg-hover text-fg-primary"
                    : "text-fg-secondary hover:bg-hover hover:text-fg-primary"
                }`}
              >
                {menuName}
              </button>

              {openMenu === menuName && (
                <div
                  role="menu"
                  className="absolute left-0 top-[calc(100%-2px)] min-w-[230px] bg-panel-elevated border border-border-subtle py-1 shadow-xl z-50"
                >
                  {items.map((item, idx) =>
                    item.separator ? (
                      <div key={idx} className="my-1 border-t border-border-subtle" />
                    ) : (
                      <button
                        key={item.label}
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          setOpenMenu(null);
                          item.onClick?.();
                        }}
                        className="w-full flex items-center justify-between px-3 py-1.5 text-left text-secondary text-fg-secondary hover:bg-accent-muted hover:text-fg-primary transition-colors duration-fast"
                      >
                        <span>{item.label}</span>
                        {item.shortcut && (
                          <span className="font-mono text-[10px] text-fg-muted ml-4">
                            {item.shortcut}
                          </span>
                        )}
                      </button>
                    )
                  )}
                </div>
              )}
            </div>
          ))}
        </nav>
      </div>

      {/* Center: Project Context + Command Palette Trigger */}
      <div
        className="flex items-center gap-2 px-3 min-w-0 flex-1 justify-center"
        data-tauri-drag-region
      >
        <span
          className="hidden xl:inline-flex items-center px-2 py-0.5 text-[11px] font-mono bg-panel-primary border border-border-subtle text-fg-secondary truncate max-w-[220px]"
          title={projectBadgeText}
        >
          {projectBadgeText}
        </span>

        <button
          type="button"
          onClick={() => setCommandPaletteOpen(true)}
          className="flex items-center justify-between gap-3 w-full max-w-[300px] h-[26px] px-2.5 bg-panel-primary border border-border-subtle text-secondary text-fg-muted hover:border-fg-muted/50 hover:text-fg-secondary transition-colors duration-fast"
          aria-label="Open Command Palette"
        >
          <span className="inline-flex items-center gap-2 truncate">
            <Search className="h-3.5 w-3.5 shrink-0" />
            <span className="truncate">Search commands, views, settings...</span>
          </span>
          <kbd className="font-mono text-[10px] text-fg-muted shrink-0">Ctrl+K</kbd>
        </button>
      </div>

      {/* Right: GitHub Repository Link + Layout Toggles + Native Window Controls */}
      <div className="flex items-center h-full shrink-0">
        <div className="flex items-center px-2 border-r border-border-subtle h-full">
          <button
            type="button"
            onClick={() => void ipc.openGithubRepository()}
            title="Open Antibits on GitHub (https://github.com/avda-d-elaha/Antibits)"
            aria-label="Open Antibits GitHub Repository"
            className="inline-flex items-center gap-1.5 px-2 h-6 bg-panel-primary border border-border-subtle text-fg-secondary hover:text-fg-primary hover:border-[#00E5A3]/60 hover:bg-hover transition-colors duration-fast"
          >
            <GitHubMarkIcon className="h-3.5 w-3.5 text-fg-primary" />
            <span className="hidden lg:inline font-mono text-[11px]">GitHub</span>
          </button>
        </div>

        <div className="flex items-center gap-0.5 px-2 border-r border-border-subtle h-full">
          <button
            type="button"
            onClick={toggleSidebar}
            title="Toggle Left Sidebar (Ctrl+B)"
            aria-label="Toggle Left Sidebar"
            aria-pressed={sidebarVisible}
            className={`p-1.5 transition-colors duration-fast ${
              sidebarVisible
                ? "text-fg-primary bg-panel-secondary"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <PanelLeft className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={toggleBottomPanel}
            title="Toggle Bottom Panel (Ctrl+J)"
            aria-label="Toggle Bottom Panel"
            aria-pressed={bottomPanelVisible}
            className={`p-1.5 transition-colors duration-fast ${
              bottomPanelVisible
                ? "text-fg-primary bg-panel-secondary"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <PanelBottom className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={toggleSplitView}
            title="Toggle Split View (Ctrl+\\)"
            aria-label="Toggle Split View"
            aria-pressed={splitViewEnabled}
            className={`p-1.5 transition-colors duration-fast ${
              splitViewEnabled
                ? "text-accent bg-accent-muted"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <Columns2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={toggleAssistant}
            title="Toggle AI Assistant Panel (Ctrl+Alt+A)"
            aria-label="Toggle AI Assistant Panel"
            aria-pressed={assistantVisible}
            className={`p-1.5 transition-colors duration-fast ${
              assistantVisible
                ? "text-fg-primary bg-panel-secondary"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <PanelRight className="h-3.5 w-3.5" />
          </button>
        </div>

        {/* Native Window Controls */}
        <div className="flex items-center h-full">
          <button
            type="button"
            onClick={() => void ipc.minimizeWindow()}
            aria-label="Minimize window"
            className="h-full w-11 flex items-center justify-center text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={async () => {
              const next = await ipc.toggleMaximizeWindow();
              setMaximized(next);
            }}
            aria-label={maximized ? "Restore window" : "Maximize window"}
            className="h-full w-11 flex items-center justify-center text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
          >
            {maximized ? <Minimize2 className="h-3.5 w-3.5" /> : <Square className="h-3 w-3" />}
          </button>
          <button
            type="button"
            onClick={() => void requestCloseApp()}
            aria-label="Close window"
            className="h-full w-11 flex items-center justify-center text-fg-secondary hover:bg-status-error/90 hover:text-white transition-colors duration-fast"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
}
