import { useEffect, useMemo, useRef, useState } from "react";
import { Search } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useProjectStore } from "@/stores/projectStore";
import { ipc } from "@/services/ipc";

interface PaletteCommand {
  id: string;
  label: string;
  category: string;
  shortcut?: string;
  run: () => void;
}

export function CommandPalette() {
  const open = useWorkspaceStore((s) => s.commandPaletteOpen);
  const setOpen = useWorkspaceStore((s) => s.setCommandPaletteOpen);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const toggleSidebar = useWorkspaceStore((s) => s.toggleSidebar);
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);
  const toggleBottomPanel = useWorkspaceStore((s) => s.toggleBottomPanel);
  const toggleSplitView = useWorkspaceStore((s) => s.toggleSplitView);
  const resetLayout = useWorkspaceStore((s) => s.resetLayout);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);
  const setActiveSettingsCategory = useWorkspaceStore((s) => s.setActiveSettingsCategory);
  const setActiveActivity = useWorkspaceStore((s) => s.setActiveActivity);
  const toggleDevFixtures = useWorkspaceStore((s) => s.toggleDevFixtures);
  const devFixturesEnabled = useWorkspaceStore((s) => s.devFixturesEnabled);
  const triggerDemoErrorState = useWorkspaceStore((s) => s.triggerDemoErrorState);
  const setAboutDialogOpen = useWorkspaceStore((s) => s.setAboutDialogOpen);
  const reopenWizard = useDiscoveryStore((s) => s.reopenWizard);
  const runToolDiscovery = useDiscoveryStore((s) => s.runToolDiscovery);
  const openNewProjectDialog = useProjectStore((s) => s.openNewProjectDialog);
  const saveActiveProject = useProjectStore((s) => s.saveActiveProject);
  const verifyActiveProjectInputs = useProjectStore((s) => s.verifyActiveProjectInputs);
  const closeActiveProject = useProjectStore((s) => s.closeActiveProject);

  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  const commands = useMemo<PaletteCommand[]>(
    () => [
      { id: "open-welcome", label: "Open Welcome / Home", category: "Workspace", run: () => openTab("welcome") },
      { id: "new-project", label: "Create New Project (.antibits)", category: "Project", run: () => openNewProjectDialog() },
      { id: "open-overview", label: "Open Project Overview", category: "Project", run: () => openTab("project-overview") },
      { id: "save-project", label: "Save Active Project", category: "Project", shortcut: "Ctrl+S", run: () => void saveActiveProject() },
      { id: "verify-inputs", label: "Verify Project Input SHA-256 Fingerprints", category: "Project", run: () => void verifyActiveProjectInputs(false) },
      { id: "close-project", label: "Close Active Project", category: "Project", run: closeActiveProject },
      { id: "open-tools", label: "Open Tool Manager", category: "Tools", run: () => openTab("tool-manager") },
      { id: "open-wizard", label: "Run First-Launch Setup Wizard", category: "Onboarding", run: () => void reopenWizard() },
      {
        id: "rescan-tools",
        label: "Rescan Environment & Tools",
        category: "Tools",
        run: () => {
          openTab("tool-manager");
          void runToolDiscovery();
        },
      },
      { id: "open-plan", label: "Open Execution Plan Preview", category: "Operations", run: () => openTab("execution-plan") },
      { id: "open-progress", label: "Open Operation Progress Tracker", category: "Operations", run: () => openTab("operation-progress") },
      { id: "open-cleanroom", label: "Open Clean-Room & Behavioral Trace Workbench", category: "Clean-Room", run: () => openTab("cleanroom") },
      { id: "open-reports", label: "Open Reports", category: "Reports", run: () => openTab("reports") },
      { id: "open-code", label: "Open Code / Artifact Viewer", category: "Workspace", run: () => openTab("code-viewer") },
      { id: "open-settings", label: "Open Application Settings", category: "Settings", shortcut: "Ctrl+,", run: () => openTab("settings") },
      { id: "toggle-sidebar", label: "Toggle Left Sidebar", category: "View", shortcut: "Ctrl+B", run: toggleSidebar },
      { id: "toggle-bottom", label: "Toggle Bottom Diagnostics Panel", category: "View", shortcut: "Ctrl+J", run: toggleBottomPanel },
      { id: "toggle-assistant", label: "Toggle AI Assistant Panel", category: "View", shortcut: "Ctrl+Alt+A", run: toggleAssistant },
      { id: "toggle-split", label: "Toggle Split Editor View", category: "View", shortcut: "Ctrl+\\", run: toggleSplitView },
      { id: "reset-layout", label: "Reset Workspace Layout", category: "View", run: resetLayout },
      {
        id: "verify-audit-chain",
        label: "Verify Cryptographic Audit Hash Chain",
        category: "Security",
        run: () => {
          setActiveActivity("settings");
          setActiveSettingsCategory("privacy");
          void ipc.verifyAuditChain().then((res) => {
            pushNotification({
              level: res.valid ? "success" : "error",
              title: res.valid ? "Audit Hash Chain Valid" : "Audit Chain Integrity Warning",
              message: res.detail,
            });
            void refreshLogs();
          });
        },
      },
      {
        id: "export-diagnostics",
        label: "Export Redacted Support Diagnostics Bundle",
        category: "Diagnostics",
        run: () => {
          void ipc.exportSupportDiagnostics().then((res) => {
            pushNotification({
              level: "success",
              title: "Support Diagnostics Exported",
              message: `Saved ${res.sizeBytes} bytes to ${res.outputPath}`,
            });
            void refreshLogs();
          });
        },
      },
      ...(import.meta.env.DEV
        ? [
            {
              id: "toggle-fixtures",
              label: devFixturesEnabled
                ? "Disable Development Fixture Previews"
                : "Enable Development Fixture Previews",
              category: "Dev Review",
              run: toggleDevFixtures,
            },
            {
              id: "demo-error",
              label: "Preview Structured Error Banner State",
              category: "Dev Review",
              run: triggerDemoErrorState,
            },
          ]
        : []),
      { id: "about", label: "About Antibits", category: "Help", run: () => setAboutDialogOpen(true) },
    ],
    [
      closeActiveProject,
      devFixturesEnabled,
      openNewProjectDialog,
      openTab,
      pushNotification,
      refreshLogs,
      reopenWizard,
      resetLayout,
      runToolDiscovery,
      saveActiveProject,
      setAboutDialogOpen,
      setActiveActivity,
      setActiveSettingsCategory,
      toggleAssistant,
      toggleBottomPanel,
      toggleDevFixtures,
      toggleSidebar,
      toggleSplitView,
      triggerDemoErrorState,
      verifyActiveProjectInputs,
    ]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter(
      (c) => c.label.toLowerCase().includes(q) || c.category.toLowerCase().includes(q)
    );
  }, [commands, query]);

  useEffect(() => {
    if (open) {
      setQuery("");
      setSelectedIndex(0);
      setTimeout(() => inputRef.current?.focus(), 0);
    }
  }, [open]);

  if (!open) return null;

  const execute = (cmd: PaletteCommand | undefined) => {
    if (!cmd) return;
    setOpen(false);
    cmd.run();
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[12vh] bg-black/60"
      role="dialog"
      aria-modal="true"
      aria-label="Command Palette"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) setOpen(false);
      }}
    >
      <div className="w-full max-w-xl bg-panel-elevated border border-border-subtle shadow-2xl overflow-hidden">
        <div className="flex items-center gap-2 px-3 py-2.5 border-b border-border-subtle bg-panel-primary">
          <Search className="h-4 w-4 text-fg-muted shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIndex(0);
            }}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                setOpen(false);
              } else if (e.key === "ArrowDown") {
                e.preventDefault();
                setSelectedIndex((i) => Math.min(i + 1, Math.max(0, filtered.length - 1)));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setSelectedIndex((i) => Math.max(i - 1, 0));
              } else if (e.key === "Enter") {
                e.preventDefault();
                execute(filtered[selectedIndex]);
              }
            }}
            placeholder="Type a command or view name..."
            className="w-full bg-transparent text-app text-fg-primary placeholder:text-fg-muted focus:outline-none"
          />
          <kbd className="font-mono text-[11px] px-1.5 py-0.5 bg-panel-secondary border border-border-subtle text-fg-muted">
            ESC
          </kbd>
        </div>

        <ul className="max-h-80 overflow-y-auto py-1" role="listbox">
          {filtered.length === 0 ? (
            <li className="px-3 py-6 text-center text-secondary text-fg-muted">
              No matching commands found.
            </li>
          ) : (
            filtered.map((cmd, idx) => (
              <li key={cmd.id} role="option" aria-selected={idx === selectedIndex}>
                <button
                  type="button"
                  onMouseEnter={() => setSelectedIndex(idx)}
                  onClick={() => execute(cmd)}
                  className={`w-full flex items-center justify-between px-3 py-2 text-left text-app transition-colors duration-fast ${
                    idx === selectedIndex
                      ? "bg-accent-muted text-fg-primary"
                      : "text-fg-secondary hover:bg-hover hover:text-fg-primary"
                  }`}
                >
                  <span className="flex items-center gap-2 min-w-0">
                    <span className="text-[11px] font-mono text-fg-muted w-24 shrink-0">
                      {cmd.category}
                    </span>
                    <span className="truncate">{cmd.label}</span>
                  </span>
                  {cmd.shortcut && (
                    <kbd className="font-mono text-[11px] px-1.5 py-0.5 bg-panel-secondary border border-border-subtle text-fg-muted shrink-0">
                      {cmd.shortcut}
                    </kbd>
                  )}
                </button>
              </li>
            ))
          )}
        </ul>
      </div>
    </div>
  );
}
