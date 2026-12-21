import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useAiStore } from "@/stores/aiStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useEngineStore } from "@/stores/engineStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import type { SetupMode } from "@/types/discovery";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  BatchFixResult,
  DependencyPlanPreview,
  DependencyProgressEvent,
  DependencyRunRecord,
  OneClickFixResult,
  RepairWorkflowResult,
  TrustedPackageSpec,
} from "@/types/dependencies";

interface DependencyStoreState {
  catalog: TrustedPackageSpec[];
  mode: SetupMode;
  selectedToolIds: string[];
  planPreview: DependencyPlanPreview | null;
  planning: boolean;
  executing: boolean;
  progress: DependencyProgressEvent | null;
  activeRun: DependencyRunRecord | null;
  runs: DependencyRunRecord[];
  repairingToolId: string | null;
  repairResult: RepairWorkflowResult | null;
  fixingToolId: string | null;
  fixingAll: boolean;
  fixResult: OneClickFixResult | null;
  batchFixResult: BatchFixResult | null;
  error: AppErrorPayload | null;

  loadInitial: () => Promise<void>;
  setMode: (mode: SetupMode) => Promise<void>;
  toggleCustomTool: (toolId: string) => Promise<void>;
  focusInstallComponent: (toolId: string) => Promise<void>;
  previewPlan: (probeLiveMetadata?: boolean) => Promise<DependencyPlanPreview | null>;
  executeApprovedPlan: () => Promise<DependencyRunRecord | null>;
  cancelActiveRun: () => Promise<void>;
  runRepairWorkflow: (toolId: string) => Promise<RepairWorkflowResult | null>;
  closeRepairResult: () => void;
  fixToolOneClick: (
    toolId: string,
    allowInstallOrElevation?: boolean
  ) => Promise<OneClickFixResult | null>;
  fixAllToolIssues: () => Promise<BatchFixResult | null>;
  closeFixResult: () => void;
  setProgress: (ev: DependencyProgressEvent | null) => void;
  selectRun: (run: DependencyRunRecord | null) => void;
  clearError: () => void;
}

export const useDependencyStore = create<DependencyStoreState>((set, get) => ({
  catalog: [],
  mode: "recommended",
  selectedToolIds: [],
  planPreview: null,
  planning: false,
  executing: false,
  progress: null,
  activeRun: null,
  runs: [],
  repairingToolId: null,
  repairResult: null,
  fixingToolId: null,
  fixingAll: false,
  fixResult: null,
  batchFixResult: null,
  error: null,

  loadInitial: async () => {
    try {
      const [catalog, runs] = await Promise.all([
        ipc.getTrustedPackageCatalog(),
        ipc.listDependencyRuns(25),
      ]);
      set({ catalog, runs, activeRun: get().activeRun ?? runs[0] ?? null });
    } catch {
      // Non-fatal on startup
    }
  },

  setMode: async (mode) => {
    set({ mode, error: null });
    await get().previewPlan(false);
  },

  toggleCustomTool: async (toolId) => {
    const prev = get().selectedToolIds;
    const next = prev.includes(toolId)
      ? prev.filter((id) => id !== toolId)
      : [...prev, toolId];
    set({ mode: "custom", selectedToolIds: next, error: null });
    await get().previewPlan(false);
  },

  focusInstallComponent: async (toolId) => {
    const prev = get().selectedToolIds;
    const next = prev.includes(toolId) ? prev : [...prev, toolId];
    set({ mode: "custom", selectedToolIds: next, error: null });
    await get().previewPlan(true);
  },

  previewPlan: async (probeLiveMetadata = true) => {
    set({ planning: true, error: null });
    try {
      const { mode, selectedToolIds } = get();
      const preview = await ipc.previewDependencyPlan(
        mode,
        mode === "custom" ? selectedToolIds : [],
        probeLiveMetadata
      );
      set({ planPreview: preview, planning: false });
      return preview;
    } catch (err) {
      set({ planning: false, error: normalizeAppError(err) });
      return null;
    }
  },

  executeApprovedPlan: async () => {
    const { mode, selectedToolIds } = get();
    set({ executing: true, progress: null, error: null });
    try {
      const run = await ipc.executeDependencyPlan(
        mode,
        mode === "custom" ? selectedToolIds : [],
        true
      );
      const runs = await ipc.listDependencyRuns(25);
      set({ executing: false, activeRun: run, runs, progress: null });
      void useWorkspaceStore.getState().refreshLogs();
      if (run.completedCount > 0) {
        await useDiscoveryStore.getState().loadInitial();
      }
      await get().previewPlan(false);
      useWorkspaceStore.getState().pushNotification({
        level: run.status === "completed" ? "success" : "warning",
        title:
          run.status === "completed"
            ? "Dependency Plan Completed"
            : "Dependency Plan Finished With Attention Needed",
        message: run.summaryMessage,
      });
      return run;
    } catch (err) {
      set({ executing: false, progress: null, error: normalizeAppError(err) });
      return null;
    }
  },

  cancelActiveRun: async () => {
    try {
      await ipc.cancelDependencyRun();
    } catch {
      // ignore
    }
  },

  runRepairWorkflow: async (toolId) => {
    set({ repairingToolId: toolId, error: null });
    try {
      const result = await ipc.runToolRepairWorkflow(toolId);
      const [runs] = await Promise.all([
        ipc.listDependencyRuns(25),
        useDiscoveryStore.getState().loadInitial(),
      ]);
      set({
        repairingToolId: null,
        repairResult: result,
        runs,
        activeRun: runs[0] ?? get().activeRun,
      });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: result.overallStatus === "completed" ? "success" : "warning",
        title: `Repair Diagnostics: ${result.displayName}`,
        message: result.summaryMessage,
      });
      return result;
    } catch (err) {
      set({ repairingToolId: null, error: normalizeAppError(err) });
      return null;
    }
  },

  fixToolOneClick: async (toolId, allowInstallOrElevation = false) => {
    set({ fixingToolId: toolId, error: null });
    try {
      const result = await ipc.fixToolOneClick(toolId, allowInstallOrElevation);
      if (!result.requiresPermission) {
        await Promise.all([
          useDiscoveryStore.getState().loadInitial(),
          useEngineStore.getState().loadCachedState(),
          toolId === "ollama-runtime" ? useAiStore.getState().detectRuntime() : Promise.resolve(),
        ]);
      }
      set({ fixingToolId: null, fixResult: result, batchFixResult: null });
      void useWorkspaceStore.getState().refreshLogs();
      if (!result.requiresPermission) {
        useWorkspaceStore.getState().pushNotification({
          level: result.fixed ? "success" : "warning",
          title: result.fixed
            ? `Fixed: ${result.displayName}`
            : `Attention Needed: ${result.displayName}`,
          message: result.summaryMessage,
        });
      }
      return result;
    } catch (err) {
      set({ fixingToolId: null, error: normalizeAppError(err) });
      return null;
    }
  },

  fixAllToolIssues: async () => {
    set({ fixingAll: true, error: null });
    try {
      const result = await ipc.fixAllToolIssues();
      await Promise.all([
        useDiscoveryStore.getState().loadInitial(),
        useEngineStore.getState().loadCachedState(),
        useAiStore.getState().detectRuntime(),
      ]);
      set({ fixingAll: false, batchFixResult: result, fixResult: null });
      void useWorkspaceStore.getState().refreshLogs();
      useWorkspaceStore.getState().pushNotification({
        level: result.fixedCount > 0 ? "success" : "info",
        title: "One-Click Batch Tool Remediation",
        message: result.summaryMessage,
      });
      return result;
    } catch (err) {
      set({ fixingAll: false, error: normalizeAppError(err) });
      return null;
    }
  },

  closeRepairResult: () => set({ repairResult: null }),
  closeFixResult: () => set({ fixResult: null, batchFixResult: null }),
  setProgress: (ev) => set({ progress: ev }),
  selectRun: (run) => set({ activeRun: run }),
  clearError: () => set({ error: null }),
}));
