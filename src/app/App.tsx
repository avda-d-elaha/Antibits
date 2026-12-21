import { useEffect } from "react";
import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { TopAppBar } from "@/components/layout/TopAppBar";
import { ActivityBar } from "@/components/layout/ActivityBar";
import { Sidebar } from "@/components/layout/Sidebar";
import { BottomPanel } from "@/components/layout/BottomPanel";
import { StatusBar } from "@/components/layout/StatusBar";
import { WorkspaceArea } from "@/components/workspace/WorkspaceArea";
import { AssistantPanel } from "@/features/assistant/AssistantPanel";
import { CommandPalette } from "@/components/dialogs/CommandPalette";
import { UnsavedChangesDialog } from "@/components/dialogs/UnsavedChangesDialog";
import { AboutDialog } from "@/components/dialogs/AboutDialog";
import { NewProjectDialog } from "@/components/dialogs/NewProjectDialog";
import { ActiveJobCloseDialog } from "@/components/dialogs/ActiveJobCloseDialog";
import { OnboardingWizard } from "@/features/onboarding/OnboardingWizard";
import { ErrorBoundary } from "@/components/feedback/ErrorBoundary";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useProjectStore } from "@/stores/projectStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import { useAiStore } from "@/stores/aiStore";
import { useDependencyStore } from "@/stores/dependencyStore";
import { ipc } from "@/services/ipc";

export function App() {
  const bootstrap = useWorkspaceStore((s) => s.bootstrap);
  const refreshMetrics = useWorkspaceStore((s) => s.refreshMetrics);
  const sidebarVisible = useWorkspaceStore((s) => s.sidebarVisible);
  const assistantVisible = useWorkspaceStore((s) => s.assistantVisible);
  const bottomPanelVisible = useWorkspaceStore((s) => s.bottomPanelVisible);
  const setCommandPaletteOpen = useWorkspaceStore((s) => s.setCommandPaletteOpen);
  const toggleSidebar = useWorkspaceStore((s) => s.toggleSidebar);
  const toggleBottomPanel = useWorkspaceStore((s) => s.toggleBottomPanel);
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);
  const toggleSplitView = useWorkspaceStore((s) => s.toggleSplitView);
  const openTab = useWorkspaceStore((s) => s.openTab);

  const loadSettings = useSettingsStore((s) => s.loadSettings);
  const monitoringEnabled = useSettingsStore(
    (s) => s.settings.performance.enableResourceMonitoring
  );
  const loadDiscoveryInitial = useDiscoveryStore((s) => s.loadInitial);
  const setDiscoveryProgress = useDiscoveryStore((s) => s.setProgress);
  const loadRecentProjects = useProjectStore((s) => s.loadRecentProjects);
  const saveActiveProject = useProjectStore((s) => s.saveActiveProject);
  const loadCachedEngineState = useEngineStore((s) => s.loadCachedState);
  const appendRunEvent = useEngineStore((s) => s.appendRunEvent);
  const loadJobs = useJobStore((s) => s.loadJobs);
  const handleJobUpdatedEvent = useJobStore((s) => s.handleJobUpdatedEvent);
  const handleJobLogEvent = useJobStore((s) => s.handleJobLogEvent);
  const initializeAi = useAiStore((s) => s.initializeAi);
  const handleAiStreamChunk = useAiStore((s) => s.handleStreamChunk);
  const loadDependencyInitial = useDependencyStore((s) => s.loadInitial);
  const setDependencyProgress = useDependencyStore((s) => s.setProgress);

  useEffect(() => {
    void loadSettings();
    void bootstrap();
    void loadDiscoveryInitial();
    void loadRecentProjects();
    void loadCachedEngineState();
    void loadJobs();
    void initializeAi();
    void loadDependencyInitial();
  }, [
    bootstrap,
    initializeAi,
    loadCachedEngineState,
    loadDependencyInitial,
    loadDiscoveryInitial,
    loadJobs,
    loadRecentProjects,
    loadSettings,
  ]);

  useEffect(() => {
    let unlistenDiscovery: (() => void) | undefined;
    let unlistenEngine: (() => void) | undefined;
    let unlistenJobUpdate: (() => void) | undefined;
    let unlistenJobLog: (() => void) | undefined;
    let unlistenAiChunk: (() => void) | undefined;
    let unlistenDepProgress: (() => void) | undefined;
    let unlistenClose: (() => void) | undefined;
    void ipc.listenDiscoveryProgress((ev) => {
      setDiscoveryProgress(ev);
    }).then((fn) => {
      unlistenDiscovery = fn;
    });
    void ipc.listenEngineRunEvent((ev) => {
      appendRunEvent(ev);
    }).then((fn) => {
      unlistenEngine = fn;
    });
    void ipc.listenJobUpdated((job) => {
      handleJobUpdatedEvent(job);
    }).then((fn) => {
      unlistenJobUpdate = fn;
    });
    void ipc.listenJobLog((entry) => {
      handleJobLogEvent(entry);
    }).then((fn) => {
      unlistenJobLog = fn;
    });
    void ipc.listenAiStreamChunk((chunk) => {
      handleAiStreamChunk(chunk);
    }).then((fn) => {
      unlistenAiChunk = fn;
    });
    void ipc.listenDependencyProgress((ev) => {
      setDependencyProgress(ev);
    }).then((fn) => {
      unlistenDepProgress = fn;
    });
    void ipc
      .listenWindowCloseRequested(
        () => useJobStore.getState().hasActiveJobs(),
        () => useJobStore.setState({ closeDialogOpen: true })
      )
      .then((fn) => {
        unlistenClose = fn;
      });
    return () => {
      unlistenDiscovery?.();
      unlistenEngine?.();
      unlistenJobUpdate?.();
      unlistenJobLog?.();
      unlistenAiChunk?.();
      unlistenDepProgress?.();
      unlistenClose?.();
    };
  }, [
    appendRunEvent,
    handleAiStreamChunk,
    handleJobLogEvent,
    handleJobUpdatedEvent,
    setDependencyProgress,
    setDiscoveryProgress,
  ]);

  // Lightweight host metrics refresh only when visible & enabled (no busy polling)
  useEffect(() => {
    if (!monitoringEnabled) return;
    const id = window.setInterval(() => {
      if (document.visibilityState === "visible") {
        void refreshMetrics();
      }
    }, 5000);
    return () => window.clearInterval(id);
  }, [monitoringEnabled, refreshMetrics]);

  // Global IDE keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (!mod) return;

      if (e.key.toLowerCase() === "k" || (e.shiftKey && e.key.toLowerCase() === "p")) {
        e.preventDefault();
        setCommandPaletteOpen(true);
      } else if (e.key.toLowerCase() === "b" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        toggleSidebar();
      } else if (e.key.toLowerCase() === "j" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        toggleBottomPanel();
      } else if (e.key === "\\" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        toggleSplitView();
      } else if (e.key.toLowerCase() === "s" && !e.shiftKey && !e.altKey) {
        e.preventDefault();
        void saveActiveProject();
      } else if (e.key === ",") {
        e.preventDefault();
        openTab("settings");
      } else if (e.altKey && e.key.toLowerCase() === "a") {
        e.preventDefault();
        toggleAssistant();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    openTab,
    saveActiveProject,
    setCommandPaletteOpen,
    toggleAssistant,
    toggleBottomPanel,
    toggleSidebar,
    toggleSplitView,
  ]);

  return (
    <div className="h-full w-full flex flex-col bg-app text-fg-primary overflow-hidden">
      <TopAppBar />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <ActivityBar />

        <PanelGroup direction="horizontal" autoSaveId="antibits-main-horizontal" className="flex-1 min-w-0">
          {sidebarVisible && (
            <>
              <Panel
                id="left-sidebar"
                order={1}
                defaultSize={18}
                minSize={13}
                maxSize={35}
                className="min-w-0 overflow-hidden"
              >
                <ErrorBoundary panelName="Sidebar">
                  <Sidebar />
                </ErrorBoundary>
              </Panel>
              <PanelResizeHandle className="ab-resize-handle-h" />
            </>
          )}

          <Panel
            id="center-column"
            order={2}
            defaultSize={57}
            minSize={35}
            className="min-w-0 overflow-hidden"
          >
            <PanelGroup direction="vertical" autoSaveId="antibits-center-vertical" className="h-full">
              <Panel
                id="workspace-main"
                order={1}
                defaultSize={bottomPanelVisible ? 74 : 100}
                minSize={35}
                className="min-h-0 overflow-hidden"
              >
                <ErrorBoundary panelName="Workspace">
                  <WorkspaceArea />
                </ErrorBoundary>
              </Panel>

              {bottomPanelVisible && (
                <>
                  <PanelResizeHandle className="ab-resize-handle-v" />
                  <Panel
                    id="bottom-panel"
                    order={2}
                    defaultSize={26}
                    minSize={14}
                    maxSize={55}
                    className="min-h-0 overflow-hidden"
                  >
                    <ErrorBoundary panelName="Bottom Panel">
                      <BottomPanel />
                    </ErrorBoundary>
                  </Panel>
                </>
              )}
            </PanelGroup>
          </Panel>

          {assistantVisible && (
            <>
              <PanelResizeHandle className="ab-resize-handle-h" />
              <Panel
                id="right-assistant"
                order={3}
                defaultSize={25}
                minSize={18}
                maxSize={40}
                className="min-w-0 overflow-hidden"
              >
                <ErrorBoundary panelName="AI Assistant">
                  <AssistantPanel />
                </ErrorBoundary>
              </Panel>
            </>
          )}
        </PanelGroup>
      </div>

      <StatusBar />

      <CommandPalette />
      <UnsavedChangesDialog />
      <AboutDialog />
      <NewProjectDialog />
      <ActiveJobCloseDialog />
      <OnboardingWizard />
    </div>
  );
}
