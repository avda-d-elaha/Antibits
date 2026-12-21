import { create } from "zustand";
import { DEFAULT_LAYOUT, ipc, normalizeAppError } from "@/services/ipc";
import type {
  AppErrorPayload,
  AppMetadata,
  DiagnosticLogEntry,
  EngineStatusSnapshot,
  PathInspectionResult,
  SystemMetricsSnapshot,
  WorkspaceLayoutState,
} from "@/types/ipc";
import type {
  ActivityId,
  BottomPanelTab,
  NotificationItem,
  SettingsCategory,
  TabKind,
  WorkspaceTab,
} from "@/types/workspace";

export const TAB_REGISTRY: Record<TabKind, Omit<WorkspaceTab, "id">> = {
  welcome: { kind: "welcome", title: "Welcome", closable: true },
  "project-overview": { kind: "project-overview", title: "Project Overview", closable: true },
  "file-info": { kind: "file-info", title: "File Information", closable: true },
  "execution-plan": { kind: "execution-plan", title: "Execution Plan", closable: true },
  "operation-progress": { kind: "operation-progress", title: "Operation Progress", closable: true },
  cleanroom: { kind: "cleanroom", title: "Clean-Room Workbench", closable: true },
  results: { kind: "results", title: "Results", closable: true },
  "code-viewer": { kind: "code-viewer", title: "Code Viewer", closable: true },
  reports: { kind: "reports", title: "Reports", closable: true },
  "tool-manager": { kind: "tool-manager", title: "Tool Manager", closable: true },
  settings: { kind: "settings", title: "Settings", closable: true },
};

function makeTab(kind: TabKind, overrideTitle?: string): WorkspaceTab {
  const base = TAB_REGISTRY[kind];
  return {
    id: kind,
    kind: base.kind,
    title: overrideTitle ?? base.title,
    closable: base.closable,
    dirty: false,
  };
}

interface WorkspaceStoreState {
  metadata: AppMetadata | null;
  engineStatus: EngineStatusSnapshot | null;
  metrics: SystemMetricsSnapshot | null;
  logs: DiagnosticLogEntry[];
  notifications: NotificationItem[];

  activeActivity: ActivityId;
  activeSettingsCategory: SettingsCategory;
  sidebarVisible: boolean;
  assistantVisible: boolean;
  bottomPanelVisible: boolean;
  splitViewEnabled: boolean;
  activeBottomTab: BottomPanelTab;

  tabs: WorkspaceTab[];
  activeTabId: string;
  secondaryTabId: string | null;
  pendingCloseTabId: string | null;

  commandPaletteOpen: boolean;
  aboutDialogOpen: boolean;
  devFixturesEnabled: boolean;
  simulatedErrorBanner: AppErrorPayload | null;

  inspectedPaths: PathInspectionResult[];
  activeInspectedPath: PathInspectionResult | null;
  importError: AppErrorPayload | null;
  inspectingPath: boolean;

  bootstrap: () => Promise<void>;
  refreshMetrics: () => Promise<void>;
  refreshLogs: () => Promise<void>;
  persistLayout: () => void;

  setActiveActivity: (activity: ActivityId) => void;
  setActiveSettingsCategory: (category: SettingsCategory) => void;
  toggleSidebar: () => void;
  toggleAssistant: () => void;
  toggleBottomPanel: () => void;
  toggleSplitView: () => void;
  setActiveBottomTab: (tab: BottomPanelTab) => void;
  resetLayout: () => void;

  openTab: (kind: TabKind, opts?: { title?: string; focusSecondary?: boolean }) => void;
  setActiveTab: (id: string) => void;
  setSecondaryTab: (id: string) => void;
  requestCloseTab: (id: string) => void;
  confirmClosePendingTab: () => void;
  cancelClosePendingTab: () => void;
  reorderTabs: (fromIndex: number, toIndex: number) => void;
  setTabDirty: (id: string, dirty: boolean) => void;

  setCommandPaletteOpen: (open: boolean) => void;
  setAboutDialogOpen: (open: boolean) => void;
  toggleDevFixtures: () => void;
  triggerDemoErrorState: () => void;
  clearDemoErrorState: () => void;

  inspectPath: (rawPath: string) => Promise<void>;
  clearImportError: () => void;
  pushNotification: (n: Omit<NotificationItem, "id" | "timestamp">) => void;
  clearNotifications: () => void;
  appendLocalLog: (level: DiagnosticLogEntry["level"], category: string, message: string) => void;
}

export const useWorkspaceStore = create<WorkspaceStoreState>((set, get) => ({
  metadata: null,
  engineStatus: null,
  metrics: null,
  logs: [],
  notifications: [],

  activeActivity: "home",
  activeSettingsCategory: "general",
  sidebarVisible: true,
  assistantVisible: true,
  bottomPanelVisible: true,
  splitViewEnabled: false,
  activeBottomTab: "logs",

  tabs: [makeTab("welcome")],
  activeTabId: "welcome",
  secondaryTabId: null,
  pendingCloseTabId: null,

  commandPaletteOpen: false,
  aboutDialogOpen: false,
  devFixturesEnabled: false,
  simulatedErrorBanner: null,

  inspectedPaths: [],
  activeInspectedPath: null,
  importError: null,
  inspectingPath: false,

  bootstrap: async () => {
    const [metadata, engineStatus, metrics, logs, layout] = await Promise.all([
      ipc.getAppMetadata(),
      ipc.getEngineStatus(),
      ipc.getSystemMetrics(),
      ipc.getDiagnosticLogs(200),
      ipc.getWorkspaceLayout(),
    ]);

    const restoredTabs: WorkspaceTab[] = (layout.openTabIds.length ? layout.openTabIds : ["welcome"])
      .filter((id): id is TabKind => id in TAB_REGISTRY)
      .map((kind) => makeTab(kind));

    const safeTabs = restoredTabs.length > 0 ? restoredTabs : [makeTab("welcome")];
    const validActive = safeTabs.some((t) => t.id === layout.activeTabId)
      ? layout.activeTabId
      : safeTabs[0]!.id;
    const validSecondary =
      layout.secondaryTabId && safeTabs.some((t) => t.id === layout.secondaryTabId)
        ? layout.secondaryTabId
        : null;

    set({
      metadata,
      engineStatus,
      metrics,
      logs,
      activeActivity: (layout.activeActivity as ActivityId) || "home",
      sidebarVisible: layout.sidebarVisible,
      assistantVisible: layout.assistantVisible,
      bottomPanelVisible: layout.bottomPanelVisible,
      splitViewEnabled: layout.splitViewEnabled && Boolean(validSecondary),
      activeBottomTab: (layout.activeBottomTab as BottomPanelTab) || "logs",
      tabs: safeTabs,
      activeTabId: validActive,
      secondaryTabId: validSecondary,
    });
  },

  refreshMetrics: async () => {
    try {
      const metrics = await ipc.getSystemMetrics();
      set({ metrics });
    } catch {
      // Keep last known sample silently
    }
  },

  refreshLogs: async () => {
    try {
      const logs = await ipc.getDiagnosticLogs(200);
      set({ logs });
    } catch {
      // Preserve existing log view
    }
  },

  persistLayout: () => {
    const s = get();
    const payload: WorkspaceLayoutState = {
      activeActivity: s.activeActivity,
      sidebarVisible: s.sidebarVisible,
      assistantVisible: s.assistantVisible,
      bottomPanelVisible: s.bottomPanelVisible,
      splitViewEnabled: s.splitViewEnabled,
      activeBottomTab: s.activeBottomTab,
      openTabIds: s.tabs.map((t) => t.id),
      activeTabId: s.activeTabId,
      secondaryTabId: s.secondaryTabId,
    };
    void ipc.saveWorkspaceLayout(payload);
  },

  setActiveActivity: (activity) => {
    const current = get().activeActivity;
    const sidebarVisible = get().sidebarVisible;
    if (current === activity && sidebarVisible && activity !== "settings" && activity !== "tools") {
      set({ sidebarVisible: false });
      get().persistLayout();
      return;
    }
    set({ activeActivity: activity, sidebarVisible: true });
    if (activity === "settings") {
      get().openTab("settings");
    } else if (activity === "tools") {
      get().openTab("tool-manager");
    } else if (activity === "operations") {
      get().openTab("execution-plan");
    } else if (activity === "cleanroom") {
      get().openTab("cleanroom");
    } else if (activity === "history") {
      get().openTab("operation-progress");
    } else if (activity === "reports") {
      get().openTab("reports");
    } else if (activity === "home") {
      get().openTab("welcome");
    }
    get().persistLayout();
  },

  setActiveSettingsCategory: (category) => {
    set({ activeSettingsCategory: category });
    get().openTab("settings");
  },

  toggleSidebar: () => {
    set((s) => ({ sidebarVisible: !s.sidebarVisible }));
    get().persistLayout();
  },

  toggleAssistant: () => {
    set((s) => ({ assistantVisible: !s.assistantVisible }));
    get().persistLayout();
  },

  toggleBottomPanel: () => {
    set((s) => ({ bottomPanelVisible: !s.bottomPanelVisible }));
    get().persistLayout();
  },

  toggleSplitView: () => {
    const s = get();
    if (s.splitViewEnabled) {
      set({ splitViewEnabled: false, secondaryTabId: null });
    } else {
      let secondary = s.tabs.find((t) => t.id !== s.activeTabId)?.id ?? null;
      let tabs = s.tabs;
      if (!secondary) {
        const companion: TabKind = s.activeTabId === "welcome" ? "project-overview" : "welcome";
        const newTab = makeTab(companion);
        tabs = [...s.tabs, newTab];
        secondary = newTab.id;
      }
      set({ tabs, splitViewEnabled: true, secondaryTabId: secondary });
    }
    get().persistLayout();
  },

  setActiveBottomTab: (tab) => {
    set({ activeBottomTab: tab, bottomPanelVisible: true });
    get().persistLayout();
  },

  resetLayout: () => {
    set({
      activeActivity: DEFAULT_LAYOUT.activeActivity as ActivityId,
      sidebarVisible: DEFAULT_LAYOUT.sidebarVisible,
      assistantVisible: DEFAULT_LAYOUT.assistantVisible,
      bottomPanelVisible: DEFAULT_LAYOUT.bottomPanelVisible,
      splitViewEnabled: false,
      activeBottomTab: "logs",
      tabs: [makeTab("welcome")],
      activeTabId: "welcome",
      secondaryTabId: null,
    });
    get().appendLocalLog("info", "workspace", "Workspace layout restored to default panel configuration.");
    get().persistLayout();
  },

  openTab: (kind, opts) => {
    const s = get();
    const exists = s.tabs.find((t) => t.id === kind);
    const tabs = exists
      ? s.tabs.map((t) => (t.id === kind && opts?.title ? { ...t, title: opts.title } : t))
      : [...s.tabs, makeTab(kind, opts?.title)];

    if (opts?.focusSecondary && s.splitViewEnabled) {
      set({ tabs, secondaryTabId: kind });
    } else {
      set({ tabs, activeTabId: kind });
    }
    get().persistLayout();
  },

  setActiveTab: (id) => {
    set({ activeTabId: id });
    get().persistLayout();
  },

  setSecondaryTab: (id) => {
    set({ secondaryTabId: id, splitViewEnabled: true });
    get().persistLayout();
  },

  requestCloseTab: (id) => {
    const tab = get().tabs.find((t) => t.id === id);
    if (!tab) return;
    if (tab.dirty) {
      set({ pendingCloseTabId: id });
      return;
    }
    const nextTabs = get().tabs.filter((t) => t.id !== id);
    const fallbackTabs = nextTabs.length > 0 ? nextTabs : [makeTab("welcome")];
    const nextActive =
      get().activeTabId === id ? fallbackTabs[fallbackTabs.length - 1]!.id : get().activeTabId;
    const nextSecondary =
      get().secondaryTabId === id
        ? fallbackTabs.find((t) => t.id !== nextActive)?.id ?? null
        : get().secondaryTabId;

    set({
      tabs: fallbackTabs,
      activeTabId: nextActive,
      secondaryTabId: nextSecondary,
      splitViewEnabled: get().splitViewEnabled && Boolean(nextSecondary),
    });
    get().persistLayout();
  },

  confirmClosePendingTab: () => {
    const id = get().pendingCloseTabId;
    if (!id) return;
    set((s) => ({
      tabs: s.tabs.map((t) => (t.id === id ? { ...t, dirty: false } : t)),
      pendingCloseTabId: null,
    }));
    get().requestCloseTab(id);
  },

  cancelClosePendingTab: () => set({ pendingCloseTabId: null }),

  reorderTabs: (fromIndex, toIndex) => {
    const tabs = [...get().tabs];
    if (
      fromIndex < 0 ||
      toIndex < 0 ||
      fromIndex >= tabs.length ||
      toIndex >= tabs.length ||
      fromIndex === toIndex
    ) {
      return;
    }
    const [moved] = tabs.splice(fromIndex, 1);
    if (moved) {
      tabs.splice(toIndex, 0, moved);
      set({ tabs });
      get().persistLayout();
    }
  },

  setTabDirty: (id, dirty) => {
    set((s) => ({
      tabs: s.tabs.map((t) => (t.id === id ? { ...t, dirty } : t)),
    }));
  },

  setCommandPaletteOpen: (open) => set({ commandPaletteOpen: open }),
  setAboutDialogOpen: (open) => set({ aboutDialogOpen: open }),

  toggleDevFixtures: () => {
    const next = !get().devFixturesEnabled;
    set({ devFixturesEnabled: next });
    get().appendLocalLog(
      "info",
      "fixtures",
      next
        ? "Development fixture previews enabled (clearly labelled; not live engine data)."
        : "Development fixture previews disabled (showing live empty Phase 1 states)."
    );
  },

  triggerDemoErrorState: () => {
    set({
      simulatedErrorBanner: {
        code: "ENGINE_OFFLINE_DEMO",
        message: "Example Error State: External REA Autopilot engine is offline.",
        technicalDetails:
          "Phase 1 error-state demonstration. No live engine process was contacted.",
        suggestedRecovery:
          "Offline mode remains functional for inspecting saved reports, changing settings, and validating local paths.",
        retryable: true,
        diagnosticId: "AB-DEMO-ERR01",
      },
    });
  },

  clearDemoErrorState: () => set({ simulatedErrorBanner: null }),

  inspectPath: async (rawPath) => {
    set({ inspectingPath: true, importError: null });
    try {
      const info = await ipc.inspectImportPath(rawPath);
      const existing = get().inspectedPaths.filter(
        (p) => p.normalizedPath.toLowerCase() !== info.normalizedPath.toLowerCase()
      );
      set({
        inspectedPaths: [info, ...existing].slice(0, 10),
        activeInspectedPath: info,
        inspectingPath: false,
        importError: null,
      });
      get().openTab("file-info", { title: `Inspect: ${info.fileName}` });
      get().pushNotification({
        level: "success",
        title: "Path Validated (Read-Only)",
        message: `${info.fileName} verified without execution.`,
      });
      void get().refreshLogs();
    } catch (err) {
      const appErr = normalizeAppError(err);
      set({ inspectingPath: false, importError: appErr });
      get().pushNotification({
        level: "error",
        title: "Path Validation Failed",
        message: appErr.message,
        diagnosticId: appErr.diagnosticId,
      });
      void get().refreshLogs();
    }
  },

  clearImportError: () => set({ importError: null }),

  pushNotification: (n) => {
    const item: NotificationItem = {
      ...n,
      id: `notif-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      timestamp: new Date().toLocaleTimeString(),
    };
    set((s) => ({
      notifications: [item, ...s.notifications].slice(0, 25),
    }));
  },

  clearNotifications: () => set({ notifications: [] }),

  appendLocalLog: (level, category, message) => {
    const entry: DiagnosticLogEntry = {
      id: `ui-${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
      timestamp: new Date().toISOString(),
      level,
      category,
      message,
      correlationId: null,
    };
    set((s) => ({
      logs: [...s.logs, entry].slice(-300),
    }));
  },
}));
