import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  DirectoryEnumerationResult,
  LoadedProject,
  RecentProjectRecord,
  SafeTextPreview,
} from "@/types/project";

interface ProjectStoreState {
  activeProject: LoadedProject | null;
  recentProjects: RecentProjectRecord[];
  selectedInputId: string | null;
  dirty: boolean;
  loading: boolean;
  error: AppErrorPayload | null;

  directoryTrees: Record<string, DirectoryEnumerationResult>;
  enumeratingDir: string | null;
  activeTextPreview: SafeTextPreview | null;
  textPreviewError: AppErrorPayload | null;

  newProjectDialogOpen: boolean;
  newProjectInitialPath: string;

  loadRecentProjects: () => Promise<void>;
  removeRecentProject: (manifestPath: string) => Promise<void>;

  openNewProjectDialog: (initialPath?: string) => void;
  closeNewProjectDialog: () => void;

  createProject: (params: {
    projectName: string;
    initialInputPath?: string;
    customManifestPath?: string;
    selectedEnvironment?: string;
    notes?: string;
  }) => Promise<LoadedProject | null>;
  openProject: (manifestPath: string) => Promise<LoadedProject | null>;
  saveActiveProject: () => Promise<boolean>;
  saveActiveProjectAs: (destinationPath: string, allowOverwrite?: boolean) => Promise<boolean>;
  renameActiveProject: (newName: string) => Promise<boolean>;
  duplicateActiveProjectConfig: (newName: string) => Promise<LoadedProject | null>;
  exportActiveProjectMetadata: (exportPath: string) => Promise<string | null>;
  closeActiveProject: () => void;

  updateProjectConfiguration: (patch: { selectedEnvironment?: string; notes?: string }) => void;

  addInputToActiveProject: (inputPath: string) => Promise<boolean>;
  removeInputFromActiveProject: (inputId: string) => Promise<boolean>;
  relocateInputInActiveProject: (inputId: string, newPath: string) => Promise<boolean>;
  verifyActiveProjectInputs: (acceptChanged?: boolean) => Promise<void>;
  setSelectedInputId: (id: string | null) => void;

  enumerateDirectory: (rootPath: string) => Promise<void>;
  cancelDirectoryEnumeration: () => Promise<void>;
  openSafeTextPreview: (path: string) => Promise<boolean>;
  clearError: () => void;
}

export const useProjectStore = create<ProjectStoreState>((set, get) => ({
  activeProject: null,
  recentProjects: [],
  selectedInputId: null,
  dirty: false,
  loading: false,
  error: null,

  directoryTrees: {},
  enumeratingDir: null,
  activeTextPreview: null,
  textPreviewError: null,

  newProjectDialogOpen: false,
  newProjectInitialPath: "",

  loadRecentProjects: async () => {
    try {
      const recentProjects = await ipc.listRecentProjects();
      set({ recentProjects });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  removeRecentProject: async (manifestPath) => {
    try {
      await ipc.removeRecentProject(manifestPath);
      await get().loadRecentProjects();
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  openNewProjectDialog: (initialPath = "") =>
    set({ newProjectDialogOpen: true, newProjectInitialPath: initialPath, error: null }),

  closeNewProjectDialog: () =>
    set({ newProjectDialogOpen: false, newProjectInitialPath: "" }),

  createProject: async (params) => {
    set({ loading: true, error: null });
    try {
      const loaded = await ipc.createProject({
        projectName: params.projectName,
        initialInputPath: params.initialInputPath || null,
        customManifestPath: params.customManifestPath || null,
        selectedEnvironment: params.selectedEnvironment || null,
        notes: params.notes || null,
      });
      set({
        activeProject: loaded,
        selectedInputId: loaded.manifest.inputs[0]?.id ?? null,
        dirty: false,
        loading: false,
        newProjectDialogOpen: false,
        newProjectInitialPath: "",
        directoryTrees: {},
        error: null,
      });
      await get().loadRecentProjects();
      return loaded;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return null;
    }
  },

  openProject: async (manifestPath) => {
    set({ loading: true, error: null });
    try {
      const loaded = await ipc.openProject(manifestPath);
      set({
        activeProject: loaded,
        selectedInputId: loaded.manifest.inputs[0]?.id ?? null,
        dirty: false,
        loading: false,
        directoryTrees: {},
        error: null,
      });
      await get().loadRecentProjects();
      return loaded;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return null;
    }
  },

  saveActiveProject: async () => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const saved = await ipc.saveProject(
        active.manifestPath,
        active.manifest,
        active.diskMtimeMs
      );
      set({ activeProject: saved, dirty: false, loading: false, error: null });
      await get().loadRecentProjects();
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  saveActiveProjectAs: async (destinationPath, allowOverwrite = false) => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const saved = await ipc.saveProjectAs(destinationPath, active.manifest, allowOverwrite);
      set({ activeProject: saved, dirty: false, loading: false, error: null });
      await get().loadRecentProjects();
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  renameActiveProject: async (newName) => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const updated = await ipc.renameProject(
        active.manifestPath,
        newName,
        active.diskMtimeMs
      );
      set({ activeProject: updated, dirty: false, loading: false, error: null });
      await get().loadRecentProjects();
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  duplicateActiveProjectConfig: async (newName) => {
    const active = get().activeProject;
    if (!active) return null;
    set({ loading: true, error: null });
    try {
      const dup = await ipc.duplicateProjectConfig(active.manifestPath, newName);
      set({
        activeProject: dup,
        selectedInputId: dup.manifest.inputs[0]?.id ?? null,
        dirty: false,
        loading: false,
        error: null,
      });
      await get().loadRecentProjects();
      return dup;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return null;
    }
  },

  exportActiveProjectMetadata: async (exportPath) => {
    const active = get().activeProject;
    if (!active) return null;
    try {
      const written = await ipc.exportProjectMetadata(active.manifestPath, exportPath);
      set({ error: null });
      return written;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  closeActiveProject: () =>
    set({
      activeProject: null,
      selectedInputId: null,
      dirty: false,
      directoryTrees: {},
      activeTextPreview: null,
      error: null,
    }),

  updateProjectConfiguration: (patch) => {
    const active = get().activeProject;
    if (!active) return;
    set({
      activeProject: {
        ...active,
        manifest: {
          ...active.manifest,
          configuration: {
            ...active.manifest.configuration,
            ...patch,
          },
        },
      },
      dirty: true,
    });
  },

  addInputToActiveProject: async (inputPath) => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const updated = await ipc.addProjectInput(
        active.manifestPath,
        inputPath,
        active.diskMtimeMs
      );
      const added = updated.manifest.inputs[updated.manifest.inputs.length - 1];
      set({
        activeProject: updated,
        selectedInputId: added?.id ?? get().selectedInputId,
        loading: false,
        dirty: false,
        error: null,
      });
      await get().loadRecentProjects();
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  removeInputFromActiveProject: async (inputId) => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const updated = await ipc.removeProjectInput(
        active.manifestPath,
        inputId,
        active.diskMtimeMs
      );
      set({
        activeProject: updated,
        selectedInputId:
          get().selectedInputId === inputId
            ? updated.manifest.inputs[0]?.id ?? null
            : get().selectedInputId,
        loading: false,
        dirty: false,
        error: null,
      });
      await get().loadRecentProjects();
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  relocateInputInActiveProject: async (inputId, newPath) => {
    const active = get().activeProject;
    if (!active) return false;
    set({ loading: true, error: null });
    try {
      const updated = await ipc.relocateProjectInput(
        active.manifestPath,
        inputId,
        newPath,
        active.diskMtimeMs
      );
      set({ activeProject: updated, loading: false, dirty: false, error: null });
      return true;
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
      return false;
    }
  },

  verifyActiveProjectInputs: async (acceptChanged = false) => {
    const active = get().activeProject;
    if (!active) return;
    set({ loading: true, error: null });
    try {
      const updated = await ipc.verifyProjectInputs(active.manifestPath, acceptChanged);
      set({ activeProject: updated, loading: false, error: null });
    } catch (err) {
      set({ loading: false, error: normalizeAppError(err) });
    }
  },

  setSelectedInputId: (id) => set({ selectedInputId: id }),

  enumerateDirectory: async (rootPath) => {
    set({ enumeratingDir: rootPath, error: null });
    try {
      const res = await ipc.enumerateProjectDirectory(rootPath, 3, 500);
      set((s) => ({
        directoryTrees: { ...s.directoryTrees, [rootPath]: res },
        enumeratingDir: null,
      }));
    } catch (err) {
      set({ enumeratingDir: null, error: normalizeAppError(err) });
    }
  },

  cancelDirectoryEnumeration: async () => {
    await ipc.cancelDirectoryEnumeration();
    set({ enumeratingDir: null });
  },

  openSafeTextPreview: async (path) => {
    set({ textPreviewError: null });
    try {
      const preview = await ipc.readSafeTextPreview(path);
      set({ activeTextPreview: preview, textPreviewError: null });
      return true;
    } catch (err) {
      set({ textPreviewError: normalizeAppError(err) });
      return false;
    }
  },

  clearError: () => set({ error: null, textPreviewError: null }),
}));
