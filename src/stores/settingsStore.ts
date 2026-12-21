import { create } from "zustand";
import { DEFAULT_SETTINGS, ipc, normalizeAppError } from "@/services/ipc";
import type { AppErrorPayload, AppSettings } from "@/types/ipc";

interface SettingsStoreState {
  settings: AppSettings;
  draft: AppSettings;
  loaded: boolean;
  saving: boolean;
  dirty: boolean;
  error: AppErrorPayload | null;
  loadSettings: () => Promise<void>;
  updateDraft: (updater: (prev: AppSettings) => AppSettings) => void;
  saveDraft: () => Promise<boolean>;
  discardDraft: () => void;
  resetToDefaults: () => Promise<void>;
  clearError: () => void;
}

export function applyThemeTokens(settings: AppSettings): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.style.setProperty("--accent", settings.appearance.accentColor);
  root.style.setProperty("--font-size-app", `${settings.appearance.fontSize}px`);
  root.style.setProperty("--font-size-code", `${settings.appearance.editorFontSize}px`);
  root.style.setProperty(
    "--font-mono",
    `"${settings.appearance.editorFont}", "Cascadia Mono", Consolas, monospace`
  );
  root.setAttribute(
    "data-reduced-motion",
    settings.appearance.reducedMotion ? "true" : "false"
  );
  const scale = [100, 125, 150, 175, 200].includes(settings.appearance.interfaceScale)
    ? settings.appearance.interfaceScale
    : 100;
  root.setAttribute("data-interface-scale", String(scale));
  root.style.setProperty("--ui-scale", String(scale / 100));
}

export const useSettingsStore = create<SettingsStoreState>((set, get) => ({
  settings: structuredClone(DEFAULT_SETTINGS),
  draft: structuredClone(DEFAULT_SETTINGS),
  loaded: false,
  saving: false,
  dirty: false,
  error: null,

  loadSettings: async () => {
    try {
      const loaded = await ipc.getSettings();
      applyThemeTokens(loaded);
      set({
        settings: loaded,
        draft: structuredClone(loaded),
        loaded: true,
        dirty: false,
        error: null,
      });
    } catch (err) {
      applyThemeTokens(DEFAULT_SETTINGS);
      set({
        loaded: true,
        error: normalizeAppError(err),
      });
    }
  },

  updateDraft: (updater) => {
    const next = updater(structuredClone(get().draft));
    // Live preview appearance tokens safely when valid
    if (/^#[0-9A-Fa-f]{6}$/.test(next.appearance.accentColor)) {
      applyThemeTokens(next);
    }
    const dirty = JSON.stringify(next) !== JSON.stringify(get().settings);
    set({ draft: next, dirty, error: null });
  },

  saveDraft: async () => {
    set({ saving: true, error: null });
    try {
      const saved = await ipc.saveSettings(get().draft);
      applyThemeTokens(saved);
      set({
        settings: saved,
        draft: structuredClone(saved),
        saving: false,
        dirty: false,
        error: null,
      });
      return true;
    } catch (err) {
      set({
        saving: false,
        error: normalizeAppError(err),
      });
      return false;
    }
  },

  discardDraft: () => {
    const saved = get().settings;
    applyThemeTokens(saved);
    set({
      draft: structuredClone(saved),
      dirty: false,
      error: null,
    });
  },

  resetToDefaults: async () => {
    set({ saving: true, error: null });
    try {
      const defaults = await ipc.resetSettings();
      applyThemeTokens(defaults);
      set({
        settings: defaults,
        draft: structuredClone(defaults),
        saving: false,
        dirty: false,
        error: null,
      });
    } catch (err) {
      set({
        saving: false,
        error: normalizeAppError(err),
      });
    }
  },

  clearError: () => set({ error: null }),
}));
