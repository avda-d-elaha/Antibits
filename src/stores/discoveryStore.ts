import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  CachedDiscoveryBundle,
  DiscoveryProgressEvent,
  OnboardingState,
  SetupMode,
  SetupPlan,
  ToolCategoryKey,
  ToolDiagnosticReport,
} from "@/types/discovery";

interface DiscoveryStoreState {
  onboarding: OnboardingState | null;
  wizardOpen: boolean;
  wizardStep: 1 | 2 | 3 | 4 | 5;

  bundle: CachedDiscoveryBundle;
  scanning: boolean;
  verifyingToolId: string | null;
  progress: DiscoveryProgressEvent | null;
  error: AppErrorPayload | null;

  selectedCategory: "all" | ToolCategoryKey;
  selectedToolId: string | null;
  diagnosticReport: ToolDiagnosticReport | null;

  setupMode: SetupMode;
  customSelectedIds: string[];
  setupPlan: SetupPlan | null;

  loadInitial: () => Promise<void>;
  setWizardOpen: (open: boolean) => void;
  setWizardStep: (step: 1 | 2 | 3 | 4 | 5) => void;
  reopenWizard: () => Promise<void>;

  setProgress: (ev: DiscoveryProgressEvent | null) => void;
  runSystemDetection: () => Promise<boolean>;
  runToolDiscovery: () => Promise<boolean>;
  cancelDiscovery: () => Promise<void>;

  verifyTool: (toolId: string) => Promise<void>;
  locateTool: (toolId: string, customPath: string) => Promise<boolean>;
  clearToolOverride: (toolId: string) => Promise<void>;
  repairToolIntegration: (toolId: string) => Promise<void>;
  loadDiagnosticReport: (toolId: string) => Promise<void>;
  closeDiagnosticReport: () => void;

  setSelectedCategory: (cat: "all" | ToolCategoryKey) => void;
  setSelectedToolId: (id: string | null) => void;

  setSetupMode: (mode: SetupMode) => Promise<void>;
  toggleCustomComponent: (toolId: string) => Promise<void>;
  refreshSetupPlan: () => Promise<void>;
  completeOnboarding: () => Promise<void>;
  clearError: () => void;
}

const EMPTY_BUNDLE: CachedDiscoveryBundle = {
  systemProfile: null,
  tools: [],
  capabilities: [],
  verification: null,
  capturedAt: null,
};

export const useDiscoveryStore = create<DiscoveryStoreState>((set, get) => ({
  onboarding: null,
  wizardOpen: false,
  wizardStep: 1,

  bundle: EMPTY_BUNDLE,
  scanning: false,
  verifyingToolId: null,
  progress: null,
  error: null,

  selectedCategory: "all",
  selectedToolId: null,
  diagnosticReport: null,

  setupMode: "recommended",
  customSelectedIds: [],
  setupPlan: null,

  loadInitial: async () => {
    try {
      const [onboarding, bundle] = await Promise.all([
        ipc.getOnboardingState(),
        ipc.getCachedDiscovery(),
      ]);
      set({
        onboarding,
        bundle,
        wizardOpen: !onboarding.completed,
        wizardStep: 1,
        setupMode: onboarding.setupMode ?? "recommended",
        customSelectedIds: onboarding.selectedComponentIds ?? [],
        selectedToolId: bundle.tools[0]?.id ?? null,
        error: null,
      });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  setWizardOpen: (open) => set({ wizardOpen: open }),
  setWizardStep: (step) => set({ wizardStep: step }),

  reopenWizard: async () => {
    set({ wizardOpen: true, wizardStep: 1, error: null });
  },

  setProgress: (ev) => set({ progress: ev }),

  runSystemDetection: async () => {
    set({ scanning: true, error: null, progress: null });
    try {
      const profile = await ipc.runSystemDetection();
      set((s) => ({
        bundle: {
          ...s.bundle,
          systemProfile: profile,
          capturedAt: profile.capturedAt,
        },
        scanning: false,
      }));
      return true;
    } catch (err) {
      set({ scanning: false, error: normalizeAppError(err) });
      return false;
    }
  },

  runToolDiscovery: async () => {
    set({ scanning: true, error: null, progress: null });
    try {
      const bundle = await ipc.runToolDiscovery();
      const prevSelected = get().selectedToolId;
      const validSelected =
        prevSelected && bundle.tools.some((t) => t.id === prevSelected)
          ? prevSelected
          : bundle.tools[0]?.id ?? null;

      set({
        bundle,
        selectedToolId: validSelected,
        scanning: false,
        error: null,
      });
      await get().refreshSetupPlan();
      return true;
    } catch (err) {
      set({ scanning: false, error: normalizeAppError(err) });
      return false;
    }
  },

  cancelDiscovery: async () => {
    await ipc.cancelDiscovery();
    set({ scanning: false });
  },

  verifyTool: async (toolId) => {
    set({ verifyingToolId: toolId, error: null });
    try {
      const bundle = await ipc.verifyTool(toolId);
      set({ bundle, verifyingToolId: null });
    } catch (err) {
      set({ verifyingToolId: null, error: normalizeAppError(err) });
    }
  },

  locateTool: async (toolId, customPath) => {
    set({ verifyingToolId: toolId, error: null });
    try {
      const bundle = await ipc.locateToolInstallation(toolId, customPath);
      set({ bundle, verifyingToolId: null });
      return true;
    } catch (err) {
      set({ verifyingToolId: null, error: normalizeAppError(err) });
      return false;
    }
  },

  clearToolOverride: async (toolId) => {
    set({ verifyingToolId: toolId, error: null });
    try {
      const bundle = await ipc.clearToolOverride(toolId);
      set({ bundle, verifyingToolId: null });
    } catch (err) {
      set({ verifyingToolId: null, error: normalizeAppError(err) });
    }
  },

  repairToolIntegration: async (toolId) => {
    set({ verifyingToolId: toolId, error: null });
    try {
      const bundle = await ipc.repairToolIntegration(toolId);
      set({ bundle, verifyingToolId: null });
    } catch (err) {
      set({ verifyingToolId: null, error: normalizeAppError(err) });
    }
  },

  loadDiagnosticReport: async (toolId) => {
    try {
      const report = await ipc.getToolDiagnosticReport(toolId);
      set({ diagnosticReport: report, error: null });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  closeDiagnosticReport: () => set({ diagnosticReport: null }),

  setSelectedCategory: (cat) => set({ selectedCategory: cat }),
  setSelectedToolId: (id) => set({ selectedToolId: id }),

  setSetupMode: async (mode) => {
    set({ setupMode: mode });
    await get().refreshSetupPlan();
  },

  toggleCustomComponent: async (toolId) => {
    const cur = get().customSelectedIds;
    const next = cur.includes(toolId) ? cur.filter((id) => id !== toolId) : [...cur, toolId];
    set({ customSelectedIds: next });
    await get().refreshSetupPlan();
  },

  refreshSetupPlan: async () => {
    const { setupMode, customSelectedIds, bundle } = get();
    if (!bundle.systemProfile) return;
    try {
      const plan = await ipc.computeSetupPlan(setupMode, customSelectedIds);
      set({ setupPlan: plan });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  completeOnboarding: async () => {
    const { setupMode, customSelectedIds } = get();
    try {
      const saved = await ipc.completeOnboarding(setupMode, customSelectedIds);
      set({ onboarding: saved, wizardOpen: false, error: null });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  clearError: () => set({ error: null }),
}));
