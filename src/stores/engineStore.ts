import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useProjectStore } from "@/stores/projectStore";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  EngineCapabilityDescriptor,
  EngineHealthReport,
  EngineRunEvent,
  EngineRunRecord,
  OperationPlan,
  OperationPreset,
  OperationSelectionMode,
  ReaArtifactContent,
  ReaArtifactListResponse,
  ReaArtifactSource,
} from "@/types/engine";

interface EngineStoreState {
  health: EngineHealthReport | null;
  capabilities: EngineCapabilityDescriptor[];
  capturedAt: string | null;
  checkingHealth: boolean;
  error: AppErrorPayload | null;

  presets: OperationPreset[];
  selectedMode: OperationSelectionMode;
  customOperationIds: string[];
  selectedPresetId: string | null;
  selectedTargetPath: string;
  selectedTargetKind: string | null;
  attachToProject: boolean;

  plan: OperationPlan | null;
  buildingPlan: boolean;

  running: boolean;
  liveEvents: EngineRunEvent[];
  latestRun: EngineRunRecord | null;
  runs: EngineRunRecord[];

  artifactsResponse: ReaArtifactListResponse | null;
  loadingArtifacts: boolean;
  selectedArtifactId: string | null;
  activeArtifactContent: ReaArtifactContent | null;
  loadingArtifactContent: boolean;
  artifactSourceFilter: "all" | ReaArtifactSource;
  artifactSearch: string;

  loadCachedState: () => Promise<void>;
  checkHealth: () => Promise<EngineHealthReport | null>;
  loadPresets: () => Promise<void>;
  savePreset: (name: string, description: string, operationIds: string[]) => Promise<boolean>;
  deletePreset: (id: string) => Promise<void>;

  setSelectedMode: (mode: OperationSelectionMode) => void;
  toggleCustomOperation: (opId: string) => void;
  setSelectedPresetId: (id: string | null) => void;
  setSelectedTarget: (path: string, inputKind: string | null) => void;
  setAttachToProject: (attach: boolean) => void;

  rebuildPlan: () => Promise<OperationPlan | null>;
  executeCurrentPlan: () => Promise<EngineRunRecord | null>;
  cancelActiveRun: () => Promise<void>;
  appendRunEvent: (ev: EngineRunEvent) => void;
  loadRuns: () => Promise<void>;

  loadArtifacts: () => Promise<void>;
  openArtifact: (artifactId: string) => Promise<void>;
  exportActiveArtifact: (destinationPath: string, overwrite?: boolean) => Promise<boolean>;
  setArtifactSourceFilter: (filter: "all" | ReaArtifactSource) => void;
  setArtifactSearch: (q: string) => void;
  clearError: () => void;
}

export const useEngineStore = create<EngineStoreState>((set, get) => ({
  health: null,
  capabilities: [],
  capturedAt: null,
  checkingHealth: false,
  error: null,

  presets: [],
  selectedMode: "recommended",
  customOperationIds: ["rea_controller_validate_path", "rea_classify", "rea_discover"],
  selectedPresetId: "builtin-pe-readonly-triage",
  selectedTargetPath: "",
  selectedTargetKind: null,
  attachToProject: true,

  plan: null,
  buildingPlan: false,

  running: false,
  liveEvents: [],
  latestRun: null,
  runs: [],

  artifactsResponse: null,
  loadingArtifacts: false,
  selectedArtifactId: null,
  activeArtifactContent: null,
  loadingArtifactContent: false,
  artifactSourceFilter: "all",
  artifactSearch: "",

  loadCachedState: async () => {
    try {
      const [cached, presets, runs] = await Promise.all([
        ipc.getCachedEngineState(),
        ipc.listOperationPresets(),
        ipc.listEngineRuns(50),
      ]);
      set({
        health: cached.health,
        capabilities: cached.capabilities,
        capturedAt: cached.capturedAt,
        presets,
        runs,
        latestRun: runs[0] ?? null,
      });
      if (cached.health) {
        useWorkspaceStore.setState({ engineStatus: cached.health.status });
      }
      void get().rebuildPlan();
    } catch {
      // Non-fatal on startup; user can trigger Check Health explicitly
    }
  },

  checkHealth: async () => {
    set({ checkingHealth: true, error: null });
    try {
      const report = await ipc.checkEngineHealth();
      const capabilities = await ipc.discoverEngineCapabilities();
      set({
        health: report,
        capabilities,
        capturedAt: report.checkedAt,
        checkingHealth: false,
      });
      useWorkspaceStore.setState({ engineStatus: report.status });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: report.status.state === "connected_read_only" ? "success" : "warning",
        title:
          report.status.state === "connected_read_only"
            ? "REA Engine Connected (Read-Only)"
            : "REA Engine Offline",
        message: report.status.summary,
        diagnosticId: report.correlationId,
      });
      await get().rebuildPlan();
      return report;
    } catch (err) {
      const appErr = normalizeAppError(err);
      set({ checkingHealth: false, error: appErr });
      void useWorkspaceStore.getState().refreshLogs();
      return null;
    }
  },

  loadPresets: async () => {
    try {
      const presets = await ipc.listOperationPresets();
      set({ presets });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  savePreset: async (name, description, operationIds) => {
    set({ error: null });
    try {
      const saved = await ipc.saveOperationPreset({ name, description, operationIds });
      const presets = await ipc.listOperationPresets();
      set({
        presets,
        selectedMode: "preset",
        selectedPresetId: saved.id,
      });
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Operation Preset Saved",
        message: `Saved preset '${saved.name}' (${saved.operationIds.length} operations).`,
      });
      await get().rebuildPlan();
      return true;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return false;
    }
  },

  deletePreset: async (id) => {
    set({ error: null });
    try {
      await ipc.deleteOperationPreset(id);
      const presets = await ipc.listOperationPresets();
      set((s) => ({
        presets,
        selectedPresetId:
          s.selectedPresetId === id ? presets[0]?.id ?? null : s.selectedPresetId,
      }));
      await get().rebuildPlan();
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  setSelectedMode: (mode) => {
    set({ selectedMode: mode });
    void get().rebuildPlan();
  },

  toggleCustomOperation: (opId) => {
    set((s) => {
      const exists = s.customOperationIds.includes(opId);
      const next = exists
        ? s.customOperationIds.filter((x) => x !== opId)
        : [...s.customOperationIds, opId];
      return { customOperationIds: next };
    });
    void get().rebuildPlan();
  },

  setSelectedPresetId: (id) => {
    set({ selectedPresetId: id });
    void get().rebuildPlan();
  },

  setSelectedTarget: (path, inputKind) => {
    set({ selectedTargetPath: path, selectedTargetKind: inputKind });
    void get().rebuildPlan();
  },

  setAttachToProject: (attach) => set({ attachToProject: attach }),

  rebuildPlan: async () => {
    const s = get();
    const project = useProjectStore.getState().activeProject;
    let targetPath = s.selectedTargetPath.trim() || null;
    let targetInputKind = s.selectedTargetKind;

    // Auto-default to active project's first input when user hasn't picked a manual target
    if (!targetPath && project && project.manifest.inputs.length > 0) {
      const selectedId = useProjectStore.getState().selectedInputId;
      const inp =
        project.manifest.inputs.find((i) => i.id === selectedId) ?? project.manifest.inputs[0];
      if (inp) {
        targetPath = inp.normalizedPath;
        targetInputKind = inp.inputKind;
      }
    }

    set({ buildingPlan: true });
    try {
      const plan = await ipc.buildOperationPlan({
        mode: s.selectedMode,
        customOperationIds: s.customOperationIds,
        presetId: s.selectedPresetId,
        projectId: project?.manifest.projectId ?? null,
        projectName: project?.manifest.projectName ?? null,
        targetPath,
        targetInputKind,
      });
      set({ plan, buildingPlan: false });
      return plan;
    } catch (err) {
      set({ buildingPlan: false, error: normalizeAppError(err) });
      return null;
    }
  },

  executeCurrentPlan: async () => {
    const plan = get().plan ?? (await get().rebuildPlan());
    if (!plan || !plan.canExecuteNow || plan.selectedOperations.length === 0) {
      return null;
    }
    const project = useProjectStore.getState().activeProject;
    set({ running: true, liveEvents: [], error: null });
    try {
      const run = await ipc.executeReadOnlyOperation({
        operationIds: plan.selectedOperations.map((s) => s.operationId),
        mode: plan.mode,
        presetName: plan.presetName,
        projectId: plan.projectId,
        projectName: plan.projectName,
        targetPath: plan.targetPath,
        targetInputKind: plan.targetInputKind,
        attachToProjectManifest: Boolean(project && get().attachToProject),
        manifestPath: project?.manifestPath ?? null,
      });
      const runs = await ipc.listEngineRuns(50);
      set({ running: false, latestRun: run, runs });

      // Refresh project manifest in memory if report was attached
      if (run.savedReportPath && project) {
        void useProjectStore.getState().openProject(project.manifestPath);
      }

      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: run.status === "completed" ? "success" : run.status === "cancelled" ? "warning" : "error",
        title: `Read-Only Run ${run.status === "completed" ? "Completed" : run.status}`,
        message: run.summary,
        diagnosticId: run.correlationId,
      });
      return run;
    } catch (err) {
      const appErr = normalizeAppError(err);
      set({ running: false, error: appErr });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: "error",
        title: "Engine Operation Blocked / Failed",
        message: appErr.message,
        diagnosticId: appErr.diagnosticId,
      });
      return null;
    }
  },

  cancelActiveRun: async () => {
    try {
      await ipc.cancelEngineOperation();
    } catch {
      // ignore
    }
  },

  appendRunEvent: (ev) => {
    set((s) => {
      if (s.liveEvents.some((e) => e.eventId === ev.eventId)) {
        return s;
      }
      const merged = [...s.liveEvents, ev].sort((a, b) => a.seq - b.seq).slice(-200);
      return { liveEvents: merged };
    });
  },

  loadRuns: async () => {
    try {
      const runs = await ipc.listEngineRuns(50);
      set({ runs, latestRun: get().latestRun ?? runs[0] ?? null });
    } catch {
      // ignore
    }
  },

  loadArtifacts: async () => {
    set({ loadingArtifacts: true, error: null });
    try {
      const resp = await ipc.listExistingReaArtifacts();
      set({ artifactsResponse: resp, loadingArtifacts: false });
      const current = get().selectedArtifactId;
      if (!current && resp.artifacts.length > 0) {
        void get().openArtifact(resp.artifacts[0]!.id);
      }
    } catch (err) {
      set({ loadingArtifacts: false, error: normalizeAppError(err) });
    }
  },

  openArtifact: async (artifactId) => {
    set({ selectedArtifactId: artifactId, loadingArtifactContent: true, error: null });
    try {
      const content = await ipc.readReaArtifact(artifactId);
      set({ activeArtifactContent: content, loadingArtifactContent: false });
    } catch (err) {
      set({ loadingArtifactContent: false, error: normalizeAppError(err) });
    }
  },

  exportActiveArtifact: async (destinationPath, overwrite = false) => {
    const active = get().activeArtifactContent;
    if (!active) return false;
    set({ error: null });
    try {
      const savedPath = await ipc.exportReaArtifact(active.id, destinationPath, overwrite);
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Report Exported",
        message: `Saved read-only copy to ${savedPath}.`,
      });
      void useWorkspaceStore.getState().refreshLogs();
      return true;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return false;
    }
  },

  setArtifactSourceFilter: (filter) => set({ artifactSourceFilter: filter }),
  setArtifactSearch: (q) => set({ artifactSearch: q }),
  clearError: () => set({ error: null }),
}));
