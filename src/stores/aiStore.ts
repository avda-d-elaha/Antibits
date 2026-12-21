import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useProjectStore } from "@/stores/projectStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  AiActionProposal,
  AiContextAttachment,
  AiConversationDetail,
  AiConversationSummary,
  AiModelDetails,
  AiRuntimeStatus,
  AiStreamChunkEvent,
} from "@/types/ai";

export type AiContextScope = "project" | "file" | "reports";

interface AiStoreState {
  runtime: AiRuntimeStatus | null;
  detectingRuntime: boolean;
  selectedModel: string;
  modelDetails: AiModelDetails | null;

  conversations: AiConversationSummary[];
  activeConversation: AiConversationDetail | null;
  historyOpen: boolean;

  contextScope: AiContextScope;
  pendingAttachments: AiContextAttachment[];
  draftPrompt: string;

  streaming: boolean;
  streamingMessageId: string | null;
  streamingBuffer: string;
  lastTokenStats: { prompt: number; eval: number; durationMs: number } | null;
  error: AppErrorPayload | null;

  initializeAi: () => Promise<void>;
  detectRuntime: () => Promise<AiRuntimeStatus | null>;
  startLocalOllama: () => Promise<AiRuntimeStatus | null>;
  selectModel: (modelName: string) => Promise<void>;

  loadConversations: () => Promise<void>;
  startNewConversation: () => Promise<AiConversationSummary | null>;
  openConversation: (conversationId: string) => Promise<void>;
  deleteConversation: (conversationId: string) => Promise<void>;
  setHistoryOpen: (open: boolean) => void;

  setContextScope: (scope: AiContextScope) => void;
  setDraftPrompt: (prompt: string) => void;
  addAttachment: (att: AiContextAttachment) => void;
  removeAttachment: (id: string) => void;
  clearAttachments: () => void;
  askAboutContext: (prompt: string, attachment: AiContextAttachment) => Promise<void>;

  sendMessage: (promptOverride?: string) => Promise<void>;
  stopGeneration: () => Promise<void>;
  handleStreamChunk: (chunk: AiStreamChunkEvent) => void;

  approveProposal: (proposal: AiActionProposal) => Promise<void>;
  declineProposal: (proposalId: string) => Promise<void>;
  clearError: () => void;
}

function buildActiveProjectSummary(): string | null {
  const project = useProjectStore.getState().activeProject;
  const inspected = useWorkspaceStore.getState().activeInspectedPath;
  if (project) {
    const inputs = project.manifest.inputs
      .map((i) => `- ${i.fileName} (${i.inputKind}, path=${i.normalizedPath}, status=${i.status})`)
      .join("\n");
    return `Project: ${project.manifest.projectName} (ID: ${project.manifest.projectId})\nEnvironment: ${project.manifest.configuration.selectedEnvironment}\nInputs (${project.manifest.inputs.length}):\n${inputs || "(none)"}`;
  }
  if (inspected) {
    return `Inspected File: ${inspected.fileName} (${inspected.inputKind}, path=${inspected.normalizedPath})`;
  }
  return null;
}

export const useAiStore = create<AiStoreState>((set, get) => ({
  runtime: null,
  detectingRuntime: false,
  selectedModel: "",
  modelDetails: null,

  conversations: [],
  activeConversation: null,
  historyOpen: false,

  contextScope: "project",
  pendingAttachments: [],
  draftPrompt: "",

  streaming: false,
  streamingMessageId: null,
  streamingBuffer: "",
  lastTokenStats: null,
  error: null,

  initializeAi: async () => {
    await Promise.all([get().detectRuntime(), get().loadConversations()]);
  },

  detectRuntime: async () => {
    set({ detectingRuntime: true, error: null });
    try {
      const status = await ipc.detectAiRuntime();
      const preferred = useSettingsStore.getState().settings.ai.preferredModel.trim();
      let chosen = get().selectedModel;

      if (status.reachable && status.models.length > 0) {
        const hasChosen = chosen && status.models.some((m) => m.name === chosen);
        if (!hasChosen) {
          const prefMatch = preferred
            ? status.models.find((m) => m.name === preferred)
            : undefined;
          const fastDefault = status.models.find((m) => m.name === "qwen2.5:3b");
          chosen = prefMatch?.name ?? fastDefault?.name ?? status.models[0]!.name;
        }
      } else {
        chosen = "";
      }

      set({
        runtime: status,
        detectingRuntime: false,
        selectedModel: chosen,
      });

      if (status.reachable && chosen) {
        void get().selectModel(chosen);
      }
      return status;
    } catch (err) {
      set({ detectingRuntime: false, error: normalizeAppError(err) });
      return null;
    }
  },

  startLocalOllama: async () => {
    set({ detectingRuntime: true, error: null });
    try {
      const status = await ipc.startLocalOllama();
      const preferred = useSettingsStore.getState().settings.ai.preferredModel.trim();
      let chosen = get().selectedModel;
      if (status.reachable && status.models.length > 0) {
        const hasChosen = chosen && status.models.some((m) => m.name === chosen);
        if (!hasChosen) {
          const prefMatch = preferred
            ? status.models.find((m) => m.name === preferred)
            : undefined;
          const fastDefault = status.models.find((m) => m.name === "qwen2.5:3b");
          chosen = prefMatch?.name ?? fastDefault?.name ?? status.models[0]!.name;
        }
      }
      set({
        runtime: status,
        detectingRuntime: false,
        selectedModel: chosen,
      });
      if (status.reachable && chosen) {
        void get().selectModel(chosen);
      }
      useWorkspaceStore.getState().pushNotification({
        level: status.reachable ? "success" : "warning",
        title: status.reachable ? "Local Ollama Started" : "Ollama Not Yet Reachable",
        message: status.statusMessage,
      });
      void useWorkspaceStore.getState().refreshLogs();
      return status;
    } catch (err) {
      set({ detectingRuntime: false, error: normalizeAppError(err) });
      return null;
    }
  },

  selectModel: async (modelName) => {
    set({ selectedModel: modelName, modelDetails: null });
    if (!modelName) return;
    try {
      const details = await ipc.getAiModelDetails(modelName);
      if (get().selectedModel === modelName) {
        set({ modelDetails: details });
      }
    } catch {
      // Non-fatal metadata fetch
    }
  },

  loadConversations: async () => {
    try {
      const conversations = await ipc.listAiConversations(50);
      set({ conversations });
      const active = get().activeConversation;
      if (!active && conversations.length > 0) {
        void get().openConversation(conversations[0]!.conversationId);
      }
    } catch {
      // Non-fatal on startup
    }
  },

  startNewConversation: async () => {
    set({ error: null });
    try {
      const project = useProjectStore.getState().activeProject;
      const summary = await ipc.createAiConversation({
        title: project ? `${project.manifest.projectName} Session` : "New Local Conversation",
        projectId: project?.manifest.projectId ?? null,
        projectName: project?.manifest.projectName ?? null,
        modelName: get().selectedModel || null,
        contextScope: get().contextScope,
      });
      const detail: AiConversationDetail = { summary, messages: [] };
      set((s) => ({
        conversations: [summary, ...s.conversations],
        activeConversation: detail,
        historyOpen: false,
        pendingAttachments: [],
      }));
      return summary;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  openConversation: async (conversationId) => {
    set({ error: null });
    try {
      const detail = await ipc.getAiConversation(conversationId);
      if (detail) {
        set({ activeConversation: detail, historyOpen: false });
      }
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  deleteConversation: async (conversationId) => {
    set({ error: null });
    try {
      await ipc.deleteAiConversation(conversationId);
      const remaining = get().conversations.filter((c) => c.conversationId !== conversationId);
      const wasActive = get().activeConversation?.summary.conversationId === conversationId;
      set({
        conversations: remaining,
        activeConversation: wasActive ? null : get().activeConversation,
      });
      if (wasActive && remaining.length > 0) {
        void get().openConversation(remaining[0]!.conversationId);
      }
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  setHistoryOpen: (open) => set({ historyOpen: open }),
  setContextScope: (scope) => set({ contextScope: scope }),
  setDraftPrompt: (prompt) => set({ draftPrompt: prompt }),

  addAttachment: (att) => {
    set((s) => ({
      pendingAttachments: [
        ...s.pendingAttachments.filter((a) => a.id !== att.id),
        att,
      ].slice(0, 4),
    }));
  },

  removeAttachment: (id) => {
    set((s) => ({
      pendingAttachments: s.pendingAttachments.filter((a) => a.id !== id),
    }));
  },

  clearAttachments: () => set({ pendingAttachments: [] }),

  askAboutContext: async (prompt, attachment) => {
    if (!useWorkspaceStore.getState().assistantVisible) {
      useWorkspaceStore.getState().toggleAssistant();
    }
    get().addAttachment(attachment);
    if (attachment.kind === "report") {
      set({ contextScope: "reports" });
    } else if (attachment.kind === "file") {
      set({ contextScope: "file" });
    }
    set({ draftPrompt: prompt });
    if (get().runtime?.reachable && get().selectedModel && !get().streaming) {
      await get().sendMessage(prompt);
    }
  },

  sendMessage: async (promptOverride) => {
    const prompt = (promptOverride ?? get().draftPrompt).trim();
    if (!prompt || get().streaming) return;

    const modelName = get().selectedModel;
    if (!modelName) {
      set({
        error: {
          code: "AI_RUNTIME_OFFLINE",
          message: "No local Ollama model is available. Start Ollama locally and click Refresh.",
          technicalDetails: "selectedModel is empty.",
          suggestedRecovery: "Launch your local Ollama server (127.0.0.1:11434) and refresh.",
          retryable: true,
          diagnosticId: "AB-AI-NOMODEL",
        },
      });
      return;
    }

    let convId = get().activeConversation?.summary.conversationId ?? null;
    if (!convId) {
      const created = await get().startNewConversation();
      if (!created) return;
      convId = created.conversationId;
    }

    const attachments = [...get().pendingAttachments];
    const includeProject = useSettingsStore.getState().settings.ai.includeProjectContext;
    const projectSummary = includeProject ? buildActiveProjectSummary() : null;

    // Optimistic local user bubble while streaming
    const tempUserId = `temp-u-${Date.now()}`;
    const optimisticUser = {
      messageId: tempUserId,
      conversationId: convId,
      role: "user" as const,
      content: prompt,
      modelName,
      attachments,
      proposals: [],
      promptTokens: null,
      evalTokens: null,
      totalDurationMs: null,
      cancelled: false,
      createdAt: new Date().toISOString(),
    };

    set((s) => ({
      draftPrompt: "",
      pendingAttachments: [],
      streaming: true,
      streamingMessageId: null,
      streamingBuffer: "",
      error: null,
      activeConversation: s.activeConversation
        ? {
            ...s.activeConversation,
            messages: [...s.activeConversation.messages, optimisticUser],
          }
        : s.activeConversation,
    }));

    try {
      const reply = await ipc.sendAiMessage({
        conversationId: convId,
        modelName,
        prompt,
        contextScope: get().contextScope,
        projectSummary,
        attachments,
      });

      const [freshDetail, freshList] = await Promise.all([
        ipc.getAiConversation(convId),
        ipc.listAiConversations(50),
      ]);

      set({
        streaming: false,
        streamingMessageId: null,
        streamingBuffer: "",
        activeConversation: freshDetail ?? get().activeConversation,
        conversations: freshList,
        lastTokenStats:
          reply.promptTokens != null || reply.evalTokens != null
            ? {
                prompt: reply.promptTokens ?? 0,
                eval: reply.evalTokens ?? 0,
                durationMs: reply.totalDurationMs ?? 0,
              }
            : get().lastTokenStats,
      });
      void useWorkspaceStore.getState().refreshLogs();
    } catch (err) {
      const appErr = normalizeAppError(err);
      const freshDetail = await ipc.getAiConversation(convId).catch(() => null);
      set({
        streaming: false,
        streamingMessageId: null,
        streamingBuffer: "",
        error: appErr,
        activeConversation: freshDetail ?? get().activeConversation,
      });
      void useWorkspaceStore.getState().refreshLogs();
    }
  },

  stopGeneration: async () => {
    try {
      await ipc.stopAiGeneration();
    } catch {
      // ignore
    }
  },

  handleStreamChunk: (chunk) => {
    const activeId = get().activeConversation?.summary.conversationId;
    if (!activeId || activeId !== chunk.conversationId) return;
    if (chunk.done) {
      set({
        lastTokenStats:
          chunk.promptTokens != null || chunk.evalTokens != null
            ? {
                prompt: chunk.promptTokens ?? 0,
                eval: chunk.evalTokens ?? 0,
                durationMs: chunk.totalDurationMs ?? 0,
              }
            : get().lastTokenStats,
      });
      return;
    }
    set((s) => ({
      streamingMessageId: chunk.messageId,
      streamingBuffer: s.streamingBuffer + chunk.delta,
    }));
  },

  approveProposal: async (proposal) => {
    set({ error: null });
    try {
      let note = "Approved by user.";
      if (proposal.actionType === "submit_pipeline_job") {
        const activeProj = useProjectStore.getState().activeProject;
        const targetPath =
          proposal.targetPath ?? activeProj?.manifest.inputs[0]?.normalizedPath ?? null;
        const job = await useJobStore.getState().submitPipelineJob({
          title: proposal.title,
          operationIds: proposal.operationIds,
          mode: "custom",
          presetName: null,
          projectId: activeProj?.manifest.projectId ?? null,
          projectName: activeProj?.manifest.projectName ?? null,
          manifestPath: activeProj?.manifestPath ?? null,
          targetPath,
          targetInputKind: targetPath?.toLowerCase().endsWith(".dll")
            ? "library_dll"
            : targetPath?.toLowerCase().endsWith(".exe")
              ? "executable_pe"
              : null,
          attachToProjectManifest: Boolean(activeProj),
          preApproved: false, // Still enforces Phase 5 pipeline approval gate!
        });
        note = job
          ? `Submitted validated job ${job.jobId} to Execution Pipeline (${job.status}).`
          : "Submission attempted (check engine status or notifications).";
      } else if (proposal.actionType === "check_engine_health") {
        useWorkspaceStore.getState().openTab("execution-plan");
        const report = await useEngineStore.getState().checkHealth();
        note = report ? `Engine health checked: ${report.status.state}.` : "Engine health checked.";
      } else if (proposal.actionType === "open_report" && proposal.artifactId) {
        useWorkspaceStore.getState().openTab("reports");
        await useEngineStore.getState().openArtifact(proposal.artifactId);
        note = `Opened report ${proposal.artifactId} read-only.`;
      } else if (proposal.actionType === "verify_project_inputs") {
        await useProjectStore.getState().verifyActiveProjectInputs(false);
        note = "Verified active project input fingerprints.";
      }

      await ipc.resolveAiActionProposal(proposal.proposalId, "executed", note);
      const convId = proposal.conversationId;
      const fresh = await ipc.getAiConversation(convId);
      if (fresh) set({ activeConversation: fresh });
      useWorkspaceStore.getState().pushNotification({
        level: "success",
        title: "Validated AI Proposal Applied",
        message: note,
      });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  declineProposal: async (proposalId) => {
    set({ error: null });
    try {
      const updated = await ipc.resolveAiActionProposal(
        proposalId,
        "declined",
        "Declined by user."
      );
      const fresh = await ipc.getAiConversation(updated.conversationId);
      if (fresh) set({ activeConversation: fresh });
    } catch (err) {
      set({ error: normalizeAppError(err) });
    }
  },

  clearError: () => set({ error: null }),
}));
