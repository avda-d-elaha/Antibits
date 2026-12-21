import { useEffect, useRef, useState } from "react";
import {
  CheckCircle2,
  Clock,
  FileCode2,
  FileText,
  History,
  Paperclip,
  Plus,
  RefreshCw,
  Send,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useProjectStore } from "@/stores/projectStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import { useAiStore, type AiContextScope } from "@/stores/aiStore";
import { StatusPill } from "@/components/common/StatusPill";
import { ParticleWaveform } from "@/components/feedback/ParticleWaveform";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import type { AiActionProposal } from "@/types/ai";

function formatBytesGb(bytes: number): string {
  if (!bytes) return "";
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

function formatTime(iso: string): string {
  return iso.includes("T") ? iso.split("T")[1]?.slice(0, 8) ?? iso : iso;
}

function stripActionBlocksForDisplay(content: string): { cleanText: string; hasActionBlock: boolean } {
  const regex = /```antibits-action[\s\S]*?```/gi;
  const hasActionBlock = regex.test(content);
  if (!hasActionBlock) return { cleanText: content, hasActionBlock: false };
  const cleanText = content.replace(/```antibits-action[\s\S]*?```/gi, "").trim();
  return { cleanText, hasActionBlock: true };
}

export function AssistantPanel() {
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);
  const activeInspectedPath = useWorkspaceStore((s) => s.activeInspectedPath);
  const activeProject = useProjectStore((s) => s.activeProject);
  const activeTextPreview = useProjectStore((s) => s.activeTextPreview);
  const activeArtifact = useEngineStore((s) => s.activeArtifactContent);
  const jobs = useJobStore((s) => s.jobs);
  const selectedJobId = useJobStore((s) => s.selectedJobId);

  const runtime = useAiStore((s) => s.runtime);
  const detectingRuntime = useAiStore((s) => s.detectingRuntime);
  const selectedModel = useAiStore((s) => s.selectedModel);
  const modelDetails = useAiStore((s) => s.modelDetails);
  const conversations = useAiStore((s) => s.conversations);
  const activeConversation = useAiStore((s) => s.activeConversation);
  const historyOpen = useAiStore((s) => s.historyOpen);
  const setHistoryOpen = useAiStore((s) => s.setHistoryOpen);
  const contextScope = useAiStore((s) => s.contextScope);
  const setContextScope = useAiStore((s) => s.setContextScope);
  const pendingAttachments = useAiStore((s) => s.pendingAttachments);
  const addAttachment = useAiStore((s) => s.addAttachment);
  const removeAttachment = useAiStore((s) => s.removeAttachment);
  const draftPrompt = useAiStore((s) => s.draftPrompt);
  const setDraftPrompt = useAiStore((s) => s.setDraftPrompt);
  const streaming = useAiStore((s) => s.streaming);
  const streamingBuffer = useAiStore((s) => s.streamingBuffer);
  const lastTokenStats = useAiStore((s) => s.lastTokenStats);
  const error = useAiStore((s) => s.error);
  const clearError = useAiStore((s) => s.clearError);

  const detectRuntime = useAiStore((s) => s.detectRuntime);
  const startLocalOllama = useAiStore((s) => s.startLocalOllama);
  const selectModel = useAiStore((s) => s.selectModel);
  const startNewConversation = useAiStore((s) => s.startNewConversation);
  const openConversation = useAiStore((s) => s.openConversation);
  const deleteConversation = useAiStore((s) => s.deleteConversation);
  const sendMessage = useAiStore((s) => s.sendMessage);
  const stopGeneration = useAiStore((s) => s.stopGeneration);
  const approveProposal = useAiStore((s) => s.approveProposal);
  const declineProposal = useAiStore((s) => s.declineProposal);

  const [attachMenuOpen, setAttachMenuOpen] = useState(false);
  const feedEndRef = useRef<HTMLDivElement | null>(null);

  const messages = activeConversation?.messages ?? [];
  const runtimeReachable = Boolean(runtime?.reachable && runtime.models.length > 0);
  const activeJob = jobs.find((j) => j.jobId === selectedJobId) ?? jobs[0] ?? null;

  useEffect(() => {
    feedEndRef.current?.scrollIntoView?.({ block: "end" });
  }, [messages.length, streamingBuffer]);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!draftPrompt.trim() || streaming) return;
    void sendMessage();
  };

  const attachActiveReport = () => {
    if (!activeArtifact) return;
    addAttachment({
      id: `report-${activeArtifact.id}`,
      kind: "report",
      label: activeArtifact.title,
      sourcePath: activeArtifact.displayPath,
      content: activeArtifact.content.slice(0, 6000),
      truncated: activeArtifact.content.length > 6000 || activeArtifact.truncated,
    });
    setContextScope("reports");
    setAttachMenuOpen(false);
  };

  const attachActiveFile = () => {
    if (!activeTextPreview) return;
    addAttachment({
      id: `file-${activeTextPreview.path}`,
      kind: "file",
      label: activeTextPreview.fileName,
      sourcePath: activeTextPreview.path,
      content: activeTextPreview.content.slice(0, 6000),
      truncated: activeTextPreview.content.length > 6000 || activeTextPreview.truncated,
    });
    setContextScope("file");
    setAttachMenuOpen(false);
  };

  const attachActiveJobSummary = () => {
    if (!activeJob) return;
    const summary = JSON.stringify(
      {
        jobId: activeJob.jobId,
        title: activeJob.title,
        status: activeJob.status,
        completedStages: activeJob.completedStages,
        totalStages: activeJob.totalStages,
        failureReason: activeJob.failureReason,
        stages: activeJob.stages.map((s) => ({
          stage: s.stageName,
          status: s.status,
          message: s.message,
          failureReason: s.failureReason,
        })),
      },
      null,
      2
    );
    addAttachment({
      id: `job-${activeJob.jobId}`,
      kind: "job_error",
      label: `Job ${activeJob.jobId} (${activeJob.status})`,
      sourcePath: activeJob.targetPath,
      content: summary,
      truncated: false,
    });
    setAttachMenuOpen(false);
  };

  const projectContextLabel = activeProject
    ? activeProject.manifest.projectName
    : activeInspectedPath
      ? activeInspectedPath.fileName
      : "No project bound";

  return (
    <aside
      aria-label="AI Assistant Panel"
      className="h-full bg-sidebar flex flex-col overflow-hidden"
    >
      {/* Header */}
      <div className="h-9 px-3 border-b border-border-subtle flex items-center justify-between shrink-0 select-none">
        <div className="flex items-center gap-2 min-w-0">
          <Sparkles className="h-3.5 w-3.5 text-accent shrink-0" />
          <span className="text-[11px] font-semibold tracking-wider text-fg-secondary truncate">
            AI ASSISTANT
          </span>
          <span
            className={`h-2 w-2 rounded-full shrink-0 ${
              runtimeReachable ? "bg-status-success" : "bg-status-warning"
            }`}
            title={runtime?.statusMessage ?? "Local Ollama status"}
          />
        </div>
        <div className="flex items-center gap-0.5 shrink-0">
          <button
            type="button"
            onClick={() => setHistoryOpen(!historyOpen)}
            title="Conversation history"
            aria-label="Conversation history"
            className={`p-1 transition-colors duration-fast ${
              historyOpen
                ? "text-accent bg-accent-muted"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <History className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={detectingRuntime || streaming}
            onClick={() => void detectRuntime()}
            title="Refresh local Ollama runtime"
            aria-label="Refresh local AI runtime"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover disabled:opacity-40 transition-colors duration-fast"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${detectingRuntime ? "animate-spin" : ""}`} />
          </button>
          <button
            type="button"
            disabled={streaming}
            onClick={() => void startNewConversation()}
            title="New conversation"
            aria-label="New conversation"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover disabled:opacity-40 transition-colors duration-fast"
          >
            <Plus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={toggleAssistant}
            title="Close AI Assistant panel"
            aria-label="Close AI Assistant panel"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover transition-colors duration-fast"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Model & Context Bar */}
      <div className="p-2.5 border-b border-border-subtle bg-panel-primary space-y-2 shrink-0">
        <div className="flex items-center justify-between gap-2">
          <label htmlFor="ai-model-select" className="text-[11px] text-fg-muted shrink-0">
            Local Model
          </label>
          <select
            id="ai-model-select"
            value={selectedModel || "unbound"}
            disabled={!runtimeReachable || streaming}
            onChange={(e) => {
              if (e.target.value !== "unbound") {
                void selectModel(e.target.value);
              }
            }}
            className="flex-1 min-w-0 h-6 px-2 bg-app border border-border-subtle text-[11px] font-mono text-fg-primary focus:border-accent focus:outline-none disabled:text-fg-muted"
          >
            {!runtimeReachable ? (
              <option value="unbound">
                {detectingRuntime ? "Detecting local Ollama..." : "Ollama Offline — Start Locally"}
              </option>
            ) : (
              runtime!.models.map((m) => (
                <option key={m.name} value={m.name}>
                  {m.name}
                  {m.parameterSize ? ` (${m.parameterSize})` : ""}
                  {m.sizeBytes ? ` · ${formatBytesGb(m.sizeBytes)}` : ""}
                </option>
              ))
            )}
          </select>
        </div>

        <div className="flex items-center justify-between gap-2 text-[11px]">
          <span className="text-fg-muted truncate">
            Context: <span className="font-mono text-fg-secondary">{projectContextLabel}</span>
          </span>
          {modelDetails?.contextLength && (
            <span className="font-mono text-[10px] text-fg-muted shrink-0">
              Ctx: {Math.round(modelDetails.contextLength / 1024)}K
            </span>
          )}
        </div>

        <div className="flex items-center justify-between gap-1">
          <div className="flex items-center gap-1">
            {(["project", "file", "reports"] as AiContextScope[]).map((scope) => (
              <button
                key={scope}
                type="button"
                onClick={() => setContextScope(scope)}
                className={`px-2 py-0.5 text-[11px] border capitalize transition-colors duration-fast ${
                  contextScope === scope
                    ? "border-accent bg-accent-muted text-fg-primary"
                    : "border-border-subtle bg-panel-secondary text-fg-muted hover:text-fg-secondary"
                }`}
              >
                {scope}
              </button>
            ))}
          </div>
          {runtime && (
            <div className="flex items-center gap-1.5">
              {runtime.installed && !runtimeReachable && (
                <button
                  type="button"
                  disabled={detectingRuntime || streaming}
                  onClick={() => void startLocalOllama()}
                  title="Starts your existing local Ollama service strictly on 127.0.0.1 (never downloads models)"
                  className="px-2 py-0.5 text-[11px] border border-accent/60 bg-accent-muted text-fg-primary hover:bg-accent hover:text-white disabled:opacity-50 transition-colors duration-fast"
                >
                  {detectingRuntime ? "Starting..." : "Start Local Ollama"}
                </button>
              )}
              <StatusPill variant={runtimeReachable ? "success" : "warning"}>
                {runtimeReachable
                  ? `Ollama ${runtime.version ?? "Local"}`
                  : runtime.installed
                    ? "Stopped"
                    : "Offline"}
              </StatusPill>
            </div>
          )}
        </div>
      </div>

      {/* Collapsible Conversation History Drawer */}
      {historyOpen && (
        <div className="border-b border-border-subtle bg-panel-secondary max-h-48 overflow-y-auto shrink-0">
          <div className="px-2.5 py-1.5 border-b border-border-subtle flex items-center justify-between text-[11px]">
            <span className="uppercase tracking-wider text-fg-muted font-medium">
              Saved Local Conversations ({conversations.length})
            </span>
            <button
              type="button"
              onClick={() => setHistoryOpen(false)}
              className="text-fg-muted hover:text-fg-primary"
            >
              Close
            </button>
          </div>
          {conversations.length === 0 ? (
            <div className="p-3 text-[11px] text-fg-muted">No saved conversations yet.</div>
          ) : (
            <div className="divide-y divide-border-subtle">
              {conversations.map((c) => {
                const active = activeConversation?.summary.conversationId === c.conversationId;
                return (
                  <div
                    key={c.conversationId}
                    className={`px-2.5 py-1.5 flex items-center justify-between gap-2 text-[11px] ${
                      active ? "bg-accent-muted" : "hover:bg-hover"
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => void openConversation(c.conversationId)}
                      className="flex-1 min-w-0 text-left"
                    >
                      <div className="text-fg-primary truncate">{c.title}</div>
                      <div className="font-mono text-[10px] text-fg-muted">
                        {c.messageCount} msg · {c.modelName ?? "local"}
                      </div>
                    </button>
                    <button
                      type="button"
                      aria-label={`Delete conversation ${c.title}`}
                      onClick={() => void deleteConversation(c.conversationId)}
                      className="p-1 text-fg-muted hover:text-status-error shrink-0"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Conversation Feed */}
      <div className="flex-1 overflow-y-auto p-3 space-y-2.5">
        {error && <ErrorBanner error={error} onDismiss={clearError} />}

        {/* Runtime Policy / Status Card when empty */}
        {messages.length === 0 && !streaming && (
          <div className="p-3 border border-border-subtle bg-panel-primary space-y-2 text-[12px]">
            <div className="flex items-center gap-1.5 text-fg-primary font-medium">
              <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
              <span>Local-Only AI Assistant (No Shell Access)</span>
            </div>
            <p className="text-fg-secondary leading-relaxed">
              {runtime?.statusMessage ??
                "Connects strictly to your existing local Ollama runtime on 127.0.0.1. Imported artifacts and reports are isolated as untrusted data."}
            </p>
            <div className="flex flex-wrap gap-1.5 pt-1">
              {[
                {
                  label: "Explain Project",
                  text: "Explain the active project context and recommend safe read-only verification steps.",
                },
                {
                  label: "Propose Read-Only Plan",
                  text: "Propose a validated read-only execution plan (antibits-action) for inspecting the active project binary.",
                },
              ].map((chip) => (
                <button
                  key={chip.label}
                  type="button"
                  disabled={!runtimeReachable || streaming}
                  onClick={() => void sendMessage(chip.text)}
                  className="px-2 py-1 text-[11px] border border-border-subtle bg-panel-secondary text-fg-primary hover:bg-hover disabled:opacity-40"
                >
                  {chip.label}
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Persisted Messages & Validated Action Proposal Cards */}
        {messages.map((m) => (
          <div key={m.messageId} className="space-y-2">
            <div
              className={`p-2.5 border text-secondary leading-relaxed ${
                m.role === "user"
                  ? "bg-panel-elevated border-accent/40 text-fg-primary"
                  : "bg-panel-secondary border-border-subtle text-fg-primary"
              }`}
            >
              <div className="flex items-center justify-between gap-2 mb-1 text-[10px] font-mono uppercase tracking-wider text-fg-muted">
                <span>
                  {m.role === "user" ? "You" : m.modelName ? `Local · ${m.modelName}` : "Assistant"}
                </span>
                <span className="inline-flex items-center gap-1.5">
                  {m.cancelled && <span className="text-status-warning">Stopped</span>}
                  <span>{formatTime(m.createdAt)}</span>
                </span>
              </div>

              {m.attachments.length > 0 && (
                <div className="flex flex-wrap gap-1 mb-1.5">
                  {m.attachments.map((att) => (
                    <span
                      key={att.id}
                      className="inline-flex items-center gap-1 px-1.5 py-0.5 text-[10px] font-mono bg-panel-primary border border-border-subtle text-fg-secondary"
                    >
                      <Paperclip className="h-2.5 w-2.5 text-accent" />
                      {att.label} (untrusted data)
                    </span>
                  ))}
                </div>
              )}

              {(() => {
                const { cleanText, hasActionBlock } =
                  m.role === "assistant" && m.proposals.length > 0
                    ? stripActionBlocksForDisplay(m.content)
                    : { cleanText: m.content, hasActionBlock: false };
                return (
                  <div className="space-y-1.5">
                    {cleanText ? (
                      <p className="whitespace-pre-wrap break-words">{cleanText}</p>
                    ) : (
                      <p className="text-[11px] text-fg-secondary italic">
                        Validated action proposal extracted below for your review.
                      </p>
                    )}
                    {hasActionBlock && (
                      <details className="text-[10px] font-mono text-fg-muted">
                        <summary className="cursor-pointer hover:text-fg-secondary select-none">
                          View raw action payload
                        </summary>
                        <pre className="mt-1 p-1.5 bg-app border border-border-subtle overflow-x-auto whitespace-pre-wrap break-all text-fg-secondary">
                          {m.content}
                        </pre>
                      </details>
                    )}
                  </div>
                );
              })()}

              {(m.promptTokens != null || m.evalTokens != null) && (
                <div className="mt-1.5 pt-1 border-t border-border-subtle/50 font-mono text-[10px] text-fg-muted flex items-center justify-between">
                  <span>
                    Tokens: {m.promptTokens ?? 0} in / {m.evalTokens ?? 0} out
                  </span>
                  {m.totalDurationMs != null && <span>{m.totalDurationMs} ms</span>}
                </div>
              )}
            </div>

            {/* Validated Action Proposals (Never Auto-Executed!) */}
            {m.proposals.map((prop) => (
              <ProposalReviewCard
                key={prop.proposalId}
                proposal={prop}
                onApprove={() => void approveProposal(prop)}
                onDecline={() => void declineProposal(prop.proposalId)}
              />
            ))}
          </div>
        ))}

        {/* Live Streaming Response Bubble + Particle Waveform */}
        {streaming && (
          <div className="p-2.5 border border-accent/50 bg-panel-secondary space-y-2">
            <div className="flex items-center justify-between text-[10px] font-mono uppercase tracking-wider text-accent">
              <span>Streaming · {selectedModel}</span>
              <Clock className="h-3 w-3 animate-pulse" />
            </div>
            {streamingBuffer ? (
              <p className="text-secondary text-fg-primary whitespace-pre-wrap break-words">
                {streamingBuffer}
              </p>
            ) : (
              <ParticleWaveform active label="Generating local response..." />
            )}
          </div>
        )}

        <div ref={feedEndRef} />
      </div>

      {/* Pending Attachments Strip */}
      {pendingAttachments.length > 0 && (
        <div className="px-2.5 py-1.5 border-t border-border-subtle bg-panel-secondary flex flex-wrap gap-1 shrink-0">
          {pendingAttachments.map((att) => (
            <span
              key={att.id}
              className="inline-flex items-center gap-1 px-1.5 py-0.5 text-[10px] font-mono bg-panel-primary border border-accent/40 text-fg-primary"
            >
              <span className="truncate max-w-[160px]">{att.label}</span>
              <button
                type="button"
                aria-label={`Remove attachment ${att.label}`}
                onClick={() => removeAttachment(att.id)}
                className="text-fg-muted hover:text-status-error"
              >
                <X className="h-2.5 w-2.5" />
              </button>
            </span>
          ))}
        </div>
      )}

      {/* Input Composer */}
      <form
        onSubmit={handleSubmit}
        className="p-2.5 border-t border-border-subtle bg-panel-primary space-y-2 shrink-0 relative"
      >
        {attachMenuOpen && (
          <div className="absolute left-2.5 bottom-[122px] right-2.5 bg-panel-elevated border border-border-subtle shadow-xl p-1.5 space-y-1 z-20 text-[12px]">
            <div className="px-2 py-1 text-[10px] font-mono uppercase text-fg-muted">
              Attach Context (Isolated as Untrusted Data)
            </div>
            <button
              type="button"
              disabled={!activeArtifact}
              onClick={attachActiveReport}
              className="w-full flex items-center gap-2 px-2 py-1.5 text-left hover:bg-hover disabled:opacity-40 text-fg-primary"
            >
              <FileText className="h-3.5 w-3.5 text-accent shrink-0" />
              <span className="truncate">
                Active Report: {activeArtifact?.title ?? "None open in Reports"}
              </span>
            </button>
            <button
              type="button"
              disabled={!activeTextPreview}
              onClick={attachActiveFile}
              className="w-full flex items-center gap-2 px-2 py-1.5 text-left hover:bg-hover disabled:opacity-40 text-fg-primary"
            >
              <FileCode2 className="h-3.5 w-3.5 text-status-info shrink-0" />
              <span className="truncate">
                Active File Preview: {activeTextPreview?.fileName ?? "None open in Code Viewer"}
              </span>
            </button>
            <button
              type="button"
              disabled={!activeJob}
              onClick={attachActiveJobSummary}
              className="w-full flex items-center gap-2 px-2 py-1.5 text-left hover:bg-hover disabled:opacity-40 text-fg-primary"
            >
              <ShieldAlert className="h-3.5 w-3.5 text-status-warning shrink-0" />
              <span className="truncate">
                Latest Pipeline Job: {activeJob ? `${activeJob.jobId} (${activeJob.status})` : "None"}
              </span>
            </button>
          </div>
        )}

        <textarea
          value={draftPrompt}
          onChange={(e) => setDraftPrompt(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              handleSubmit(e);
            }
          }}
          rows={3}
          disabled={streaming}
          placeholder={
            runtimeReachable
              ? "Ask about project artifacts, reports, errors, or supported plans..."
              : "Start local Ollama (127.0.0.1:11434) and click Refresh to chat..."
          }
          aria-label="AI Assistant instructions"
          className="w-full p-2 bg-app border border-border-subtle text-secondary text-fg-primary placeholder:text-fg-muted resize-none focus:border-accent focus:outline-none disabled:opacity-60"
        />

        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setAttachMenuOpen((v) => !v)}
              title="Attach active report, file, or job context"
              aria-label="Attach context"
              className={`p-1.5 border border-border-subtle transition-colors duration-fast ${
                attachMenuOpen
                  ? "text-accent bg-accent-muted"
                  : "text-fg-secondary hover:text-fg-primary hover:bg-hover"
              }`}
            >
              <Paperclip className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={!streaming}
              onClick={() => void stopGeneration()}
              title="Stop generation"
              aria-label="Stop generation"
              className="p-1.5 border border-border-subtle text-fg-muted enabled:text-status-error enabled:border-status-error/50 enabled:hover:bg-status-error/10 disabled:opacity-40"
            >
              <Square className="h-3 w-3" />
            </button>
          </div>

          <button
            type="submit"
            disabled={!runtimeReachable || streaming || !draftPrompt.trim()}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40 disabled:cursor-not-allowed transition-opacity duration-fast"
          >
            <Send className="h-3 w-3" />
            {streaming ? "Streaming..." : "Send"}
          </button>
        </div>

        <div className="flex items-center justify-between text-[10px] font-mono text-fg-muted pt-1 border-t border-border-subtle/60">
          <span className="inline-flex items-center gap-1">
            <ShieldAlert className="h-3 w-3 text-status-success" />
            Local-only · No shell
          </span>
          <span>
            {lastTokenStats
              ? `Tokens: ${lastTokenStats.prompt} in / ${lastTokenStats.eval} out`
              : runtimeReachable
                ? "Tokens: Ready"
                : "Tokens: Offline"}
          </span>
        </div>
      </form>
    </aside>
  );
}

function ProposalReviewCard({
  proposal,
  onApprove,
  onDecline,
}: {
  proposal: AiActionProposal;
  onApprove: () => void;
  onDecline: () => void;
}) {
  const isPending = proposal.status === "pending";
  return (
    <div className="p-2.5 border border-status-warning/45 bg-panel-primary space-y-2 text-[12px]">
      <div className="flex items-center justify-between gap-2">
        <span className="font-medium text-fg-primary">Proposed Action Review</span>
        <StatusPill
          variant={
            proposal.status === "executed" || proposal.status === "approved"
              ? "success"
              : proposal.status === "declined"
                ? "neutral"
                : "warning"
          }
        >
          {proposal.status}
        </StatusPill>
      </div>
      <div className="text-fg-primary font-medium">{proposal.title}</div>
      <p className="text-[11px] text-fg-secondary leading-snug">{proposal.description}</p>
      {proposal.operationIds.length > 0 && (
        <div className="font-mono text-[10px] text-status-info">
          Validated Ops: {proposal.operationIds.join(", ")}
        </div>
      )}
      {proposal.targetPath && (
        <div className="font-mono text-[10px] text-fg-muted break-all">
          Target: {proposal.targetPath}
        </div>
      )}
      {proposal.resultNote && (
        <div className="text-[11px] text-status-success flex items-center gap-1">
          <CheckCircle2 className="h-3 w-3 shrink-0" />
          <span>{proposal.resultNote}</span>
        </div>
      )}
      {isPending && (
        <div className="flex items-center gap-1.5 pt-1">
          <button
            type="button"
            onClick={onApprove}
            className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] bg-accent text-white font-medium hover:opacity-90"
          >
            <CheckCircle2 className="h-3 w-3" />
            Approve &amp; Apply
          </button>
          <button
            type="button"
            onClick={onDecline}
            className="inline-flex items-center gap-1 px-2.5 py-1 text-[11px] border border-border-subtle bg-panel-secondary text-fg-secondary hover:text-fg-primary hover:bg-hover"
          >
            <XCircle className="h-3 w-3" />
            Decline
          </button>
        </div>
      )}
    </div>
  );
}
