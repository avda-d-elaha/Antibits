import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import type {
  CleanRoomBuildResult,
  CleanRoomWorkspaceRecord,
  DifferentialTraceReport,
  RegistryFootprintDiff,
  RegistryFootprintSnapshot,
  RegistryFootprintSummary,
  SandboxTraceSession,
} from "@/types/cleanroom";
import type { AppErrorPayload } from "@/types/ipc";

interface CleanRoomStoreState {
  scanningRegistry: boolean;
  activeRegistrySnapshot: RegistryFootprintSnapshot | null;
  registrySnapshots: RegistryFootprintSummary[];
  registryDiff: RegistryFootprintDiff | null;

  preparingTrace: boolean;
  launchingTrace: boolean;
  parsingTrace: boolean;
  traceSessions: SandboxTraceSession[];
  activeTraceSessionId: string | null;
  traceDiff: DifferentialTraceReport | null;

  scaffolding: boolean;
  building: boolean;
  workspaces: CleanRoomWorkspaceRecord[];
  activeWorkspaceId: string | null;
  lastBuild: CleanRoomBuildResult | null;

  error: AppErrorPayload | null;

  loadInitial: () => Promise<void>;
  scanRegistry: (label?: string) => Promise<RegistryFootprintSnapshot | null>;
  diffRegistry: (baselineId: string, currentId: string) => Promise<RegistryFootprintDiff | null>;

  prepareTrace: (targetPath: string) => Promise<SandboxTraceSession | null>;
  launchTrace: (sessionId: string, approved: boolean) => Promise<SandboxTraceSession | null>;
  parseTrace: (
    sessionId: string,
    traceFilePath: string,
    processFilter?: string
  ) => Promise<SandboxTraceSession | null>;
  diffTraces: (
    baselineSessionId: string,
    comparisonSessionId: string
  ) => Promise<DifferentialTraceReport | null>;
  selectTraceSession: (id: string | null) => void;

  generateSpecAndScaffold: (params: {
    projectName: string;
    targetPath: string;
    language: "rust" | "c_cmake";
    traceSessionId?: string | null;
    customOutputDir?: string | null;
  }) => Promise<CleanRoomWorkspaceRecord | null>;
  buildAndVerify: (workspaceId: string, approved: boolean) => Promise<CleanRoomBuildResult | null>;
  selectWorkspace: (id: string | null) => void;
  clearError: () => void;
}

export const useCleanRoomStore = create<CleanRoomStoreState>((set, get) => ({
  scanningRegistry: false,
  activeRegistrySnapshot: null,
  registrySnapshots: [],
  registryDiff: null,

  preparingTrace: false,
  launchingTrace: false,
  parsingTrace: false,
  traceSessions: [],
  activeTraceSessionId: null,
  traceDiff: null,

  scaffolding: false,
  building: false,
  workspaces: [],
  activeWorkspaceId: null,
  lastBuild: null,

  error: null,

  loadInitial: async () => {
    try {
      const [registrySnapshots, traceSessions, workspaces] = await Promise.all([
        ipc.listRegistrySnapshots(20),
        ipc.listSandboxTraceSessions(20),
        ipc.listCleanroomWorkspaces(20),
      ]);
      set({
        registrySnapshots,
        traceSessions,
        workspaces,
        activeTraceSessionId: get().activeTraceSessionId ?? traceSessions[0]?.sessionId ?? null,
        activeWorkspaceId: get().activeWorkspaceId ?? workspaces[0]?.workspaceId ?? null,
        lastBuild: get().lastBuild ?? workspaces[0]?.lastBuild ?? null,
      });
    } catch {
      // Non-fatal on startup
    }
  },

  scanRegistry: async (label) => {
    set({ scanningRegistry: true, error: null });
    try {
      const snap = await ipc.scanInstalledAppsRegistry(label);
      const list = await ipc.listRegistrySnapshots(20);
      set({
        scanningRegistry: false,
        activeRegistrySnapshot: snap,
        registrySnapshots: list,
      });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Registry Footprint Captured",
        message: `${snap.totalApps} installed apps & ${snap.totalAppPaths} App Paths recorded read-only.`,
      });
      return snap;
    } catch (err) {
      set({ scanningRegistry: false, error: normalizeAppError(err) });
      return null;
    }
  },

  diffRegistry: async (baselineId, currentId) => {
    set({ error: null });
    try {
      const diff = await ipc.diffRegistryFootprintSnapshots(baselineId, currentId);
      set({ registryDiff: diff });
      return diff;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  prepareTrace: async (targetPath) => {
    set({ preparingTrace: true, error: null });
    try {
      const session = await ipc.prepareSandboxTraceSession(targetPath);
      const list = await ipc.listSandboxTraceSessions(20);
      set({
        preparingTrace: false,
        traceSessions: list.length ? list : [session, ...get().traceSessions],
        activeTraceSessionId: session.sessionId,
      });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Isolated Sandbox Trace Prepared",
        message: `Generated ${session.sessionId} (Networking=Disable, Input=ReadOnly).`,
      });
      return session;
    } catch (err) {
      set({ preparingTrace: false, error: normalizeAppError(err) });
      return null;
    }
  },

  launchTrace: async (sessionId, approved) => {
    set({ launchingTrace: true, error: null });
    try {
      const updated = await ipc.launchSandboxTraceSession(sessionId, approved);
      const list = await ipc.listSandboxTraceSessions(20);
      set({
        launchingTrace: false,
        traceSessions: list.length
          ? list
          : get().traceSessions.map((s) => (s.sessionId === sessionId ? updated : s)),
      });
      void useWorkspaceStore.getState().refreshLogs();
      return updated;
    } catch (err) {
      set({ launchingTrace: false, error: normalizeAppError(err) });
      return null;
    }
  },

  parseTrace: async (sessionId, traceFilePath, processFilter) => {
    set({ parsingTrace: true, error: null });
    try {
      const updated = await ipc.parseSandboxTraceOutput(sessionId, traceFilePath, processFilter);
      const list = await ipc.listSandboxTraceSessions(20);
      set({
        parsingTrace: false,
        traceSessions: list.length
          ? list
          : get().traceSessions.map((s) => (s.sessionId === sessionId ? updated : s)),
        activeTraceSessionId: updated.sessionId,
      });
      void useWorkspaceStore.getState().refreshLogs();
      return updated;
    } catch (err) {
      set({ parsingTrace: false, error: normalizeAppError(err) });
      return null;
    }
  },

  diffTraces: async (baselineSessionId, comparisonSessionId) => {
    set({ error: null });
    try {
      const diff = await ipc.diffSandboxTraceSessions(baselineSessionId, comparisonSessionId);
      set({ traceDiff: diff });
      return diff;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  selectTraceSession: (id) => set({ activeTraceSessionId: id }),

  generateSpecAndScaffold: async (params) => {
    set({ scaffolding: true, error: null });
    try {
      const ws = await ipc.generateCleanroomSpecAndScaffold(params);
      const list = await ipc.listCleanroomWorkspaces(20);
      set({
        scaffolding: false,
        workspaces: list.length ? list : [ws, ...get().workspaces],
        activeWorkspaceId: ws.workspaceId,
        lastBuild: ws.lastBuild,
      });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Clean-Room Spec & Scaffold Ready",
        message: `Created isolated ${ws.language} workspace '${ws.name}' (original files untouched).`,
      });
      return ws;
    } catch (err) {
      set({ scaffolding: false, error: normalizeAppError(err) });
      return null;
    }
  },

  buildAndVerify: async (workspaceId, approved) => {
    set({ building: true, error: null });
    try {
      const build = await ipc.buildAndVerifyCleanroomWorkspace(workspaceId, approved);
      const list = await ipc.listCleanroomWorkspaces(20);
      set({
        building: false,
        lastBuild: build,
        workspaces: list.length ? list : get().workspaces,
      });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: build.success ? "success" : "warning",
        title: build.success ? "Clean-Room Build Verified" : "Clean-Room Build Needs Review",
        message: `${build.compilerUsed} finished in ${build.durationMs} ms (original untouched: ${
          build.originalSha256VerifiedUnchanged ? "YES" : "CHECK"
        }).`,
      });
      return build;
    } catch (err) {
      set({ building: false, error: normalizeAppError(err) });
      return null;
    }
  },

  selectWorkspace: (id) => {
    const found = get().workspaces.find((w) => w.workspaceId === id);
    set({ activeWorkspaceId: id, lastBuild: found?.lastBuild ?? null });
  },

  clearError: () => set({ error: null }),
}));
