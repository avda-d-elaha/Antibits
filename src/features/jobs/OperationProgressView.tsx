import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  BookmarkCheck,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  FileText,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  SkipForward,
  Square,
  TerminalSquare,
  XCircle,
} from "lucide-react";
import { useJobStore, type JobListFilter, type PipelineSubTab } from "@/stores/jobStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useEngineStore } from "@/stores/engineStore";
import { useAiStore } from "@/stores/aiStore";
import { EmptyState } from "@/components/feedback/EmptyState";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { ParticleWaveform } from "@/components/feedback/ParticleWaveform";
import { StatusPill, type PillVariant } from "@/components/common/StatusPill";
import type { JobStageState, PipelineJobRecord } from "@/types/jobs";

function stateLabel(state: JobStageState): string {
  switch (state) {
    case "pending":
      return "Pending";
    case "waiting_for_approval":
      return "Waiting for approval";
    case "queued":
      return "Queued";
    case "running":
      return "Running";
    case "paused":
      return "Paused";
    case "completed":
      return "Completed";
    case "failed":
      return "Failed";
    case "cancelled":
      return "Cancelled";
    case "skipped":
      return "Skipped";
    case "interrupted":
      return "Interrupted";
    case "unavailable":
      return "Unavailable";
  }
}

function stateVariant(state: JobStageState): PillVariant {
  switch (state) {
    case "completed":
      return "success";
    case "running":
    case "queued":
      return "info";
    case "waiting_for_approval":
    case "paused":
    case "interrupted":
    case "cancelled":
      return "warning";
    case "failed":
      return "error";
    case "skipped":
      return "accent";
    default:
      return "neutral";
  }
}

function formatTime(iso: string | null): string {
  if (!iso) return "—";
  return iso.includes("T") ? iso.split("T")[1]?.slice(0, 8) ?? iso : iso;
}

function formatDuration(ms: number): string {
  if (ms <= 0) return "—";
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(2)} s`;
}

export function OperationProgressView() {
  const jobs = useJobStore((s) => s.jobs);
  const selectedJobId = useJobStore((s) => s.selectedJobId);
  const selectJob = useJobStore((s) => s.selectJob);
  const activeSubTab = useJobStore((s) => s.activeSubTab);
  const setActiveSubTab = useJobStore((s) => s.setActiveSubTab);
  const jobFilter = useJobStore((s) => s.jobFilter);
  const setJobFilter = useJobStore((s) => s.setJobFilter);
  const logsPage = useJobStore((s) => s.logsPage);
  const loadingLogs = useJobStore((s) => s.loadingLogs);
  const logLevelFilter = useJobStore((s) => s.logLevelFilter);
  const setLogLevelFilter = useJobStore((s) => s.setLogLevelFilter);
  const logSearch = useJobStore((s) => s.logSearch);
  const setLogSearch = useJobStore((s) => s.setLogSearch);
  const loadMoreLogs = useJobStore((s) => s.loadMoreLogs);
  const checkpointsBundle = useJobStore((s) => s.checkpointsBundle);
  const loadingCheckpoints = useJobStore((s) => s.loadingCheckpoints);
  const loadJobs = useJobStore((s) => s.loadJobs);
  const loadCheckpoints = useJobStore((s) => s.loadCheckpoints);
  const approveAndStartJob = useJobStore((s) => s.approveAndStartJob);
  const stopJob = useJobStore((s) => s.stopJob);
  const retryJob = useJobStore((s) => s.retryJob);
  const resumeFromCheckpoint = useJobStore((s) => s.resumeFromCheckpoint);
  const error = useJobStore((s) => s.error);
  const clearError = useJobStore((s) => s.clearError);

  const openTab = useWorkspaceStore((s) => s.openTab);
  const openArtifact = useEngineStore((s) => s.openArtifact);
  const askAboutContext = useAiStore((s) => s.askAboutContext);

  const [expandedStages, setExpandedStages] = useState<Record<string, boolean>>({});

  useEffect(() => {
    void loadJobs();
  }, [loadJobs]);

  const interruptedJobs = useMemo(
    () => jobs.filter((j) => j.status === "interrupted"),
    [jobs]
  );

  const filteredJobs = useMemo(() => {
    return jobs.filter((j) => {
      if (jobFilter === "active") {
        return j.status === "running" || j.status === "queued" || j.status === "waiting_for_approval";
      }
      if (jobFilter === "interrupted") return j.status === "interrupted";
      if (jobFilter === "failed") return j.status === "failed" || j.status === "cancelled";
      if (jobFilter === "completed") return j.status === "completed";
      return true;
    });
  }, [jobs, jobFilter]);

  const activeJob: PipelineJobRecord | null =
    jobs.find((j) => j.jobId === selectedJobId) ?? filteredJobs[0] ?? jobs[0] ?? null;

  const filteredLogs = useMemo(() => {
    const entries = logsPage?.entries ?? [];
    const q = logSearch.trim().toLowerCase();
    return entries.filter((entry) => {
      if (logLevelFilter !== "all" && entry.level !== logLevelFilter) return false;
      if (q && !entry.message.toLowerCase().includes(q) && !entry.category.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [logsPage, logLevelFilter, logSearch]);

  const toggleStage = (stageId: string) => {
    setExpandedStages((prev) => ({ ...prev, [stageId]: !prev[stageId] }));
  };

  const handleOpenResults = (job: PipelineJobRecord) => {
    openTab("reports");
    void openArtifact(`run::${job.jobId}`);
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Top Bar */}
      <div className="px-5 py-3 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <h1 className="text-section font-semibold text-fg-primary">
              Visual Execution Pipeline &amp; Job Management
            </h1>
            <StatusPill variant="accent">Phase 5</StatusPill>
            {interruptedJobs.length > 0 && (
              <StatusPill variant="warning">
                {interruptedJobs.length} Interrupted Recovery
              </StatusPill>
            )}
          </div>
          <p className="text-[12px] text-fg-muted">
            Real stage tracking, explicit approval gates, bounded structured logs, and verified
            checkpoint resume. Pause and progress percentages are never simulated.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => openTab("execution-plan")}
            className="px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
          >
            New Job Plan
          </button>
          <button
            type="button"
            onClick={() => {
              void loadJobs();
              if (activeSubTab === "checkpoints") void loadCheckpoints();
            }}
            className="inline-flex items-center gap-1.5 px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Refresh
          </button>
        </div>
      </div>

      {/* Interrupted-Job Startup Recovery Banner */}
      {interruptedJobs.length > 0 && (
        <div className="px-5 py-2.5 border-b border-status-warning/50 bg-status-warning/10 flex flex-wrap items-center justify-between gap-2 shrink-0 text-[12px]">
          <div className="flex items-center gap-2 text-status-warning">
            <AlertTriangle className="h-4 w-4 shrink-0" />
            <span>
              <strong>Interrupted Job Recovery:</strong> {interruptedJobs.length} job
              {interruptedJobs.length === 1 ? "" : "s"} did not finish before shutdown. Resumable
              checkpoints were preserved in SQLite.
            </span>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={() => selectJob(interruptedJobs[0]!.jobId)}
              className="px-2.5 py-1 border border-status-warning/50 bg-panel-primary text-fg-primary hover:bg-hover"
            >
              Inspect {interruptedJobs[0]!.jobId}
            </button>
            {interruptedJobs[0]!.controls.resumeCheckpointId && (
              <button
                type="button"
                onClick={() =>
                  void resumeFromCheckpoint(interruptedJobs[0]!.controls.resumeCheckpointId!)
                }
                className="px-2.5 py-1 bg-accent text-white font-medium hover:opacity-90"
              >
                Resume from Checkpoint
              </button>
            )}
          </div>
        </div>
      )}

      {error && (
        <div className="px-5 pt-3 shrink-0">
          <ErrorBanner error={error} onDismiss={clearError} />
        </div>
      )}

      {/* Main Split Workspace */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {/* Left Job List */}
        <div className="w-64 shrink-0 border-r border-border-subtle bg-sidebar flex flex-col min-h-0">
          <div className="p-2.5 border-b border-border-subtle space-y-2 shrink-0">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted font-medium">
              Jobs ({jobs.length})
            </div>
            <div className="flex flex-wrap gap-1">
              {(
                [
                  { id: "all", label: "All" },
                  { id: "active", label: "Active" },
                  { id: "interrupted", label: "Interrupted" },
                  { id: "failed", label: "Failed" },
                  { id: "completed", label: "Done" },
                ] as { id: JobListFilter; label: string }[]
              ).map((f) => (
                <button
                  key={f.id}
                  type="button"
                  onClick={() => setJobFilter(f.id)}
                  className={`px-2 py-0.5 text-[11px] border transition-colors duration-fast ${
                    jobFilter === f.id
                      ? "border-accent bg-accent-muted text-fg-primary"
                      : "border-border-subtle bg-panel-primary text-fg-muted hover:text-fg-secondary"
                  }`}
                >
                  {f.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-border-subtle">
            {filteredJobs.length === 0 ? (
              <div className="p-4 text-[12px] text-fg-muted space-y-2">
                <div>No pipeline jobs in this view yet.</div>
                <button
                  type="button"
                  onClick={() => openTab("execution-plan")}
                  className="px-2.5 py-1 border border-border-subtle bg-panel-primary text-fg-primary hover:bg-hover"
                >
                  Open Execution Plan
                </button>
              </div>
            ) : (
              filteredJobs.map((job) => {
                const selected = activeJob?.jobId === job.jobId;
                return (
                  <button
                    key={job.jobId}
                    type="button"
                    onClick={() => selectJob(job.jobId)}
                    className={`w-full text-left p-2.5 space-y-1 transition-colors duration-fast ${
                      selected
                        ? "bg-accent-muted border-l-2 border-accent"
                        : "hover:bg-hover"
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-1">
                      <span className="font-mono text-[11px] font-medium text-fg-primary">
                        {job.jobId}
                      </span>
                      <StatusPill variant={stateVariant(job.status)}>
                        {stateLabel(job.status)}
                      </StatusPill>
                    </div>
                    <div className="text-[12px] text-fg-secondary truncate">{job.title}</div>
                    <div className="flex items-center justify-between font-mono text-[10px] text-fg-muted">
                      <span>
                        {job.completedStages}/{job.totalStages} stages
                      </span>
                      <span>{formatDuration(job.durationMs)}</span>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>

        {/* Right Detail Panel */}
        <div className="flex-1 min-w-0 flex flex-col overflow-hidden bg-panel-primary">
          {!activeJob ? (
            <div className="h-full flex items-center justify-center">
              <EmptyState
                icon={<Activity className="h-4 w-4" />}
                badge="Visual Execution Pipeline"
                title="No Pipeline Jobs Yet"
                description="Submit a validated read-only plan from Execution Plan to track stages, review approval gates, inspect structured per-job logs, and manage resumable checkpoints."
                actions={
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => openTab("execution-plan")}
                      className="px-3.5 py-1.5 bg-accent text-white text-secondary font-medium hover:opacity-90"
                    >
                      Open Execution Plan
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setActiveSubTab("checkpoints");
                        void loadCheckpoints();
                      }}
                      className="px-3.5 py-1.5 bg-panel-elevated border border-border-subtle text-secondary text-fg-primary hover:bg-hover"
                    >
                      Inspect REA Checkpoints
                    </button>
                  </div>
                }
              />
            </div>
          ) : (
            <div className="flex-1 min-h-0 flex flex-col overflow-hidden">
              {/* Job Header & Control Bar */}
              <div className="p-4 border-b border-border-subtle bg-panel-secondary space-y-3 shrink-0">
                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div className="space-y-1 min-w-0">
                    <div className="flex flex-wrap items-center gap-2">
                      <h2 className="text-section font-semibold text-fg-primary truncate">
                        {activeJob.title}
                      </h2>
                      <StatusPill variant={stateVariant(activeJob.status)}>
                        {stateLabel(activeJob.status)}
                      </StatusPill>
                      {activeJob.resumedFromCheckpointId && (
                        <StatusPill variant="accent">
                          Resumed from {activeJob.resumedFromCheckpointId}
                        </StatusPill>
                      )}
                    </div>
                    <div className="font-mono text-[11px] text-fg-muted flex flex-wrap items-center gap-x-3 gap-y-0.5">
                      <span>{activeJob.jobId}</span>
                      <span>Correlation: {activeJob.correlationId}</span>
                      <span>
                        Stages: {activeJob.completedStages}/{activeJob.totalStages} verified
                      </span>
                      <span>Duration: {formatDuration(activeJob.durationMs)}</span>
                    </div>
                  </div>

                  {/* Honest Capability-Driven Job Controls (Section 13) */}
                  <div className="flex flex-wrap items-center gap-1.5 shrink-0">
                    {(activeJob.controls.canApprove || activeJob.controls.canStart) && (
                      <button
                        type="button"
                        onClick={() => void approveAndStartJob(activeJob.jobId)}
                        className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-accent text-white text-[12px] font-medium hover:opacity-90"
                      >
                        <Play className="h-3.5 w-3.5" />
                        {activeJob.controls.canApprove ? "Approve & Start" : "Start"}
                      </button>
                    )}

                    {/* Pause is NEVER simulated — honestly disabled with clear engine explanation */}
                    <button
                      type="button"
                      disabled
                      title={
                        activeJob.controls.pauseUnavailableReason ??
                        "Mid-subprocess pause is not supported by REA Autopilot CLI."
                      }
                      className="inline-flex items-center gap-1 px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-[12px] text-fg-muted opacity-55 cursor-not-allowed"
                    >
                      <Pause className="h-3.5 w-3.5" />
                      Pause
                    </button>

                    {activeJob.controls.canResumeCheckpoint &&
                      activeJob.controls.resumeCheckpointId && (
                        <button
                          type="button"
                          onClick={() =>
                            void resumeFromCheckpoint(activeJob.controls.resumeCheckpointId!)
                          }
                          className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-accent text-white text-[12px] font-medium hover:opacity-90"
                        >
                          <BookmarkCheck className="h-3.5 w-3.5" />
                          Resume Checkpoint
                        </button>
                      )}

                    {activeJob.controls.canStop && (
                      <button
                        type="button"
                        onClick={() => void stopJob(activeJob.jobId)}
                        className="inline-flex items-center gap-1 px-2.5 py-1.5 border border-status-error/60 bg-status-error/10 text-[12px] text-status-error hover:bg-status-error/20"
                      >
                        <Square className="h-3.5 w-3.5" />
                        Stop
                      </button>
                    )}

                    {activeJob.controls.canRetry && (
                      <button
                        type="button"
                        onClick={() => void retryJob(activeJob.jobId, false)}
                        className="inline-flex items-center gap-1 px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                      >
                        <RotateCcw className="h-3.5 w-3.5" />
                        Retry
                      </button>
                    )}

                    {activeJob.controls.canOpenResults && (
                      <button
                        type="button"
                        onClick={() => handleOpenResults(activeJob)}
                        className="inline-flex items-center gap-1.5 px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                      >
                        <FileText className="h-3.5 w-3.5 text-accent" />
                        Open Results
                      </button>
                    )}

                    <button
                      type="button"
                      onClick={() =>
                        void askAboutContext(
                          activeJob.failureReason
                            ? `Explain why job ${activeJob.jobId} failed or halted and suggest safe recovery steps.`
                            : `Summarize the stage results of pipeline job ${activeJob.jobId}.`,
                          {
                            id: `job-${activeJob.jobId}`,
                            kind: "job_error",
                            label: `${activeJob.jobId} (${activeJob.status})`,
                            sourcePath: activeJob.targetPath,
                            content: JSON.stringify(
                              {
                                jobId: activeJob.jobId,
                                status: activeJob.status,
                                failureReason: activeJob.failureReason,
                                stages: activeJob.stages.map((s) => ({
                                  name: s.stageName,
                                  status: s.status,
                                  message: s.message,
                                  failureReason: s.failureReason,
                                })),
                              },
                              null,
                              2
                            ),
                            truncated: false,
                          }
                        )
                      }
                      className="inline-flex items-center gap-1 px-2.5 py-1.5 border border-border-subtle bg-panel-primary text-[12px] text-fg-primary hover:bg-hover"
                    >
                      Ask AI
                    </button>
                  </div>
                </div>

                {/* Measurable Stage Fraction Bar + Indeterminate Waveform when Running */}
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-[11px] font-mono">
                    <span className="text-fg-secondary">
                      Verified Stage Completion: {activeJob.completedStages} /{" "}
                      {activeJob.totalStages} stages
                    </span>
                    {activeJob.status === "running" || activeJob.status === "queued" ? (
                      <ParticleWaveform active label="Executing stage (progress unmeasured inside subprocess)" />
                    ) : (
                      <span className="text-fg-muted">
                        {activeJob.totalStages > 0
                          ? `${Math.round((activeJob.completedStages / activeJob.totalStages) * 100)}% of stages completed`
                          : "0 stages"}
                      </span>
                    )}
                  </div>
                  <div className="h-1.5 w-full bg-app border border-border-subtle overflow-hidden">
                    <div
                      className={`h-full transition-all duration-200 ${
                        activeJob.status === "failed"
                          ? "bg-status-error"
                          : activeJob.status === "interrupted" || activeJob.status === "cancelled"
                            ? "bg-status-warning"
                            : "bg-status-success"
                      }`}
                      style={{
                        width: `${
                          activeJob.totalStages > 0
                            ? (activeJob.completedStages / activeJob.totalStages) * 100
                            : 0
                        }%`,
                      }}
                    />
                  </div>
                </div>

                {/* Approval / Failure / Recovery Notice */}
                {activeJob.status === "waiting_for_approval" && (
                  <div className="p-2.5 bg-panel-primary border border-status-warning/50 text-[12px] text-status-warning flex items-center justify-between gap-3">
                    <span>
                      Explicit Approval Gate active (Privacy &amp; Security setting). Review the
                      stages below and click <strong>Approve &amp; Start</strong> to run.
                    </span>
                  </div>
                )}

                {activeJob.failureReason && (
                  <div className="p-2.5 bg-panel-primary border border-status-error/50 text-[12px] space-y-1">
                    <div className="text-status-error font-medium">{activeJob.failureReason}</div>
                    {activeJob.recoveryHint && (
                      <div className="text-fg-secondary">{activeJob.recoveryHint}</div>
                    )}
                  </div>
                )}

                {/* Sub-tabs: Stages | Structured Logs | Checkpoints */}
                <div className="flex items-center gap-1 pt-1" role="tablist">
                  {(
                    [
                      { id: "stages", label: `Pipeline Stages (${activeJob.stages.length})` },
                      {
                        id: "logs",
                        label: `Structured Logs (${logsPage?.jobId === activeJob.jobId ? logsPage.totalCount : "…"})`,
                      },
                      {
                        id: "checkpoints",
                        label: `Checkpoints (${activeJob.checkpoints.length})`,
                      },
                    ] as { id: PipelineSubTab; label: string }[]
                  ).map((tab) => (
                    <button
                      key={tab.id}
                      type="button"
                      role="tab"
                      aria-selected={activeSubTab === tab.id}
                      onClick={() => setActiveSubTab(tab.id)}
                      className={`px-3 py-1 text-[12px] border transition-colors duration-fast ${
                        activeSubTab === tab.id
                          ? "border-accent bg-accent-muted text-fg-primary"
                          : "border-border-subtle bg-panel-primary text-fg-muted hover:text-fg-secondary"
                      }`}
                    >
                      {tab.label}
                    </button>
                  ))}
                </div>
              </div>

              {/* Sub-tab Body */}
              <div className="flex-1 min-h-0 overflow-y-auto p-4">
                {activeSubTab === "stages" && (
                  <div className="max-w-4xl space-y-2.5">
                    {activeJob.stages.map((stage) => {
                      const open = Boolean(expandedStages[stage.id]);
                      return (
                        <div
                          key={stage.id}
                          className="border border-border-subtle bg-panel-secondary p-3.5 space-y-2"
                        >
                          <div className="flex flex-wrap items-center justify-between gap-2">
                            <div className="flex items-center gap-2 min-w-0">
                              <span className="font-mono text-[11px] px-1.5 py-0.5 bg-panel-primary border border-border-subtle text-fg-muted shrink-0">
                                {String(stage.stageIndex + 1).padStart(2, "0")}
                              </span>
                              {stage.status === "completed" ? (
                                <CheckCircle2 className="h-4 w-4 text-status-success shrink-0" />
                              ) : stage.status === "failed" ? (
                                <XCircle className="h-4 w-4 text-status-error shrink-0" />
                              ) : stage.status === "skipped" ? (
                                <SkipForward className="h-4 w-4 text-accent shrink-0" />
                              ) : stage.status === "running" ? (
                                <Activity className="h-4 w-4 text-status-info animate-pulse shrink-0" />
                              ) : (
                                <Clock className="h-4 w-4 text-fg-muted shrink-0" />
                              )}
                              <span className="font-medium text-fg-primary truncate">
                                {stage.stageName}
                              </span>
                            </div>

                            <div className="flex items-center gap-2 shrink-0">
                              <span className="font-mono text-[11px] text-fg-muted">
                                Start {formatTime(stage.startedAt)} · {formatDuration(stage.durationMs)}
                              </span>
                              <StatusPill variant={stateVariant(stage.status)}>
                                {stateLabel(stage.status)}
                              </StatusPill>
                            </div>
                          </div>

                          <div className="flex flex-wrap items-center justify-between gap-2 text-[12px] text-fg-secondary">
                            <span>
                              Tool:{" "}
                              <span className="font-mono text-fg-primary">{stage.toolInUse}</span>
                            </span>
                            <span className="font-mono text-[11px] text-status-info">
                              {stage.reaSubcommand}
                            </span>
                          </div>

                          <p className="text-[12px] text-fg-secondary">{stage.message}</p>

                          {stage.generatedArtifacts.length > 0 && (
                            <div className="flex flex-wrap items-center gap-1.5">
                              <span className="text-[11px] text-fg-muted">Artifacts:</span>
                              {stage.generatedArtifacts.map((art) => (
                                <span
                                  key={art}
                                  className="px-1.5 py-0.5 font-mono text-[10px] border border-status-success/40 bg-status-success/10 text-status-success"
                                >
                                  {art}
                                </span>
                              ))}
                            </div>
                          )}

                          {stage.failureReason && (
                            <div className="p-2 bg-panel-primary border border-status-error/40 text-[12px] space-y-1">
                              <div className="text-status-error">{stage.failureReason}</div>
                              {stage.recoveryActions.length > 0 && (
                                <div className="text-[11px] text-fg-muted">
                                  Recovery: {stage.recoveryActions.join(" · ")}
                                </div>
                              )}
                            </div>
                          )}

                          <div className="pt-1 flex items-center justify-between">
                            <button
                              type="button"
                              onClick={() => toggleStage(stage.id)}
                              className="inline-flex items-center gap-1 text-[11px] text-accent hover:underline"
                            >
                              {open ? (
                                <ChevronDown className="h-3.5 w-3.5" />
                              ) : (
                                <ChevronRight className="h-3.5 w-3.5" />
                              )}
                              {open ? "Hide Stage Details" : "View Details"}
                            </button>
                            {stage.exitCode !== null && (
                              <span className="font-mono text-[11px] text-fg-muted">
                                exit {stage.exitCode}
                              </span>
                            )}
                          </div>

                          {open && (
                            <div className="pt-2 border-t border-border-subtle space-y-1.5">
                              {stage.stderrExcerpt && (
                                <div className="p-2 bg-app border border-status-warning/40 font-mono text-[11px] text-status-warning">
                                  stderr: {stage.stderrExcerpt}
                                </div>
                              )}
                              <pre className="p-2.5 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary overflow-x-auto max-h-60 overflow-y-auto">
                                {stage.outputJson
                                  ? JSON.stringify(stage.outputJson, null, 2)
                                  : stage.rawStdout || "No structured output recorded for this stage yet."}
                              </pre>
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}

                {activeSubTab === "logs" && (
                  <div className="space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <TerminalSquare className="h-4 w-4 text-accent" />
                        <span className="text-[12px] font-medium text-fg-primary">
                          Structured Per-Job Logs ({filteredLogs.length} /{" "}
                          {logsPage?.totalCount ?? 0})
                        </span>
                      </div>
                      <div className="flex items-center gap-2">
                        <input
                          type="text"
                          aria-label="Filter job logs"
                          value={logSearch}
                          onChange={(e) => setLogSearch(e.target.value)}
                          placeholder="Search logs..."
                          className="h-7 w-40 px-2 bg-app border border-border-subtle text-[12px] text-fg-primary"
                        />
                        <select
                          aria-label="Job log level filter"
                          value={logLevelFilter}
                          onChange={(e) => setLogLevelFilter(e.target.value)}
                          className="h-7 px-2 bg-app border border-border-subtle text-[12px] text-fg-secondary"
                        >
                          <option value="all">All Levels</option>
                          <option value="info">Info</option>
                          <option value="warn">Warn</option>
                          <option value="error">Error</option>
                        </select>
                      </div>
                    </div>

                    <div className="border border-border-subtle bg-app p-2.5 font-mono text-[11px] space-y-1 max-h-[420px] overflow-y-auto">
                      {filteredLogs.length === 0 ? (
                        <div className="py-6 text-center text-fg-muted font-sans">
                          No log entries match this filter.
                        </div>
                      ) : (
                        filteredLogs.map((entry) => {
                          const color =
                            entry.level === "error"
                              ? "text-status-error"
                              : entry.level === "warn"
                                ? "text-status-warning"
                                : "text-status-info";
                          return (
                            <div
                              key={`${entry.id}-${entry.seq}`}
                              className="flex items-start gap-2 py-0.5 hover:bg-hover/40 px-1"
                            >
                              <span className="text-fg-muted shrink-0">#{entry.seq}</span>
                              <span className="text-fg-muted shrink-0">
                                {formatTime(entry.timestamp)}
                              </span>
                              <span className={`uppercase w-11 shrink-0 ${color}`}>
                                [{entry.level}]
                              </span>
                              <span className="text-accent shrink-0">{entry.category}</span>
                              <span className="text-fg-secondary break-all">{entry.message}</span>
                            </div>
                          );
                        })
                      )}
                    </div>

                    {logsPage?.hasMore && (
                      <button
                        type="button"
                        disabled={loadingLogs}
                        onClick={() => void loadMoreLogs()}
                        className="px-3 py-1 border border-border-subtle bg-panel-secondary text-[12px] text-fg-primary hover:bg-hover disabled:opacity-50"
                      >
                        {loadingLogs ? "Loading..." : "Load More Log Entries"}
                      </button>
                    )}
                  </div>
                )}

                {activeSubTab === "checkpoints" && (
                  <div className="max-w-4xl space-y-5">
                    {/* Antibits Persisted Pipeline Checkpoints */}
                    <div className="space-y-2.5">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-2">
                          <BookmarkCheck className="h-4 w-4 text-accent" />
                          <h3 className="text-secondary font-semibold text-fg-primary">
                            Antibits Pipeline Checkpoints (SQLite)
                          </h3>
                        </div>
                        <button
                          type="button"
                          onClick={() => void loadCheckpoints()}
                          disabled={loadingCheckpoints}
                          className="px-2.5 py-1 border border-border-subtle bg-panel-secondary text-[11px] text-fg-primary hover:bg-hover"
                        >
                          {loadingCheckpoints ? "Scanning..." : "Refresh Checkpoints"}
                        </button>
                      </div>

                      {activeJob.checkpoints.length === 0 ? (
                        <div className="p-3 bg-panel-secondary border border-border-subtle text-[12px] text-fg-muted">
                          No checkpoints saved for {activeJob.jobId} yet. Checkpoints are recorded
                          automatically after each verified stage completes or if a job is halted.
                        </div>
                      ) : (
                        <div className="space-y-2">
                          {activeJob.checkpoints.map((cp) => (
                            <div
                              key={cp.checkpointId}
                              className="p-3 bg-panel-secondary border border-border-subtle flex flex-wrap items-center justify-between gap-3 text-[12px]"
                            >
                              <div className="space-y-0.5 min-w-0">
                                <div className="flex items-center gap-2">
                                  <span className="font-mono text-fg-primary font-medium">
                                    {cp.checkpointId}
                                  </span>
                                  <span className="text-fg-primary">{cp.label}</span>
                                  <StatusPill variant={cp.resumable ? "warning" : "success"}>
                                    {cp.resumable ? "Resumable" : "Complete"}
                                  </StatusPill>
                                </div>
                                <div className="text-[11px] text-fg-muted">{cp.notes}</div>
                                <div className="font-mono text-[10px] text-fg-muted">
                                  Completed: {cp.completedOperationIds.join(", ") || "none"} ·
                                  Remaining: {cp.remainingOperationIds.join(", ") || "none"}
                                </div>
                              </div>
                              {cp.resumable && cp.remainingOperationIds.length > 0 && (
                                <button
                                  type="button"
                                  onClick={() => void resumeFromCheckpoint(cp.checkpointId)}
                                  className="px-3 py-1 bg-accent text-white text-[12px] font-medium hover:opacity-90 shrink-0"
                                >
                                  Resume from Checkpoint
                                </button>
                              )}
                            </div>
                          ))}
                        </div>
                      )}
                    </div>

                    {/* Real REA Autopilot Workspace Checkpoints (job_state.json via rea_autopilot.py status) */}
                    <div className="space-y-2.5 pt-3 border-t border-border-subtle">
                      <div className="flex items-center gap-2">
                        <ShieldCheck className="h-4 w-4 text-status-success" />
                        <h3 className="text-secondary font-semibold text-fg-primary">
                          Verified REA Autopilot Workspace Checkpoints (job_state.json)
                        </h3>
                      </div>

                      {checkpointsBundle?.notes.map((n, i) => (
                        <p key={i} className="text-[12px] text-status-warning">
                          {n}
                        </p>
                      ))}

                      {!checkpointsBundle || checkpointsBundle.reaWorkspaces.length === 0 ? (
                        <div className="p-3 bg-panel-secondary border border-border-subtle text-[12px] text-fg-muted">
                          Click &ldquo;Refresh Checkpoints&rdquo; while WSL2 is online to inspect
                          existing REA Autopilot <code>job_state.json</code> workspaces read-only.
                        </div>
                      ) : (
                        <div className="space-y-2">
                          {checkpointsBundle.reaWorkspaces.map((ws) => (
                            <div
                              key={ws.workspacePath}
                              className="p-3.5 bg-panel-secondary border border-border-subtle space-y-2 text-[12px]"
                            >
                              <div className="flex flex-wrap items-center justify-between gap-2">
                                <div className="flex items-center gap-2">
                                  <span className="font-mono font-medium text-fg-primary">
                                    {ws.jobId}
                                  </span>
                                  {ws.verifiedViaCli && (
                                    <StatusPill variant="success">
                                      Verified via rea_autopilot.py status
                                    </StatusPill>
                                  )}
                                </div>
                                <span className="font-mono text-[10px] text-fg-muted">
                                  Updated: {ws.updatedUtc ?? "—"}
                                </span>
                              </div>
                              <div className="font-mono text-[11px] text-fg-muted break-all">
                                {ws.workspacePath}
                              </div>
                              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                                {ws.stages.map((st) => (
                                  <div
                                    key={st.stageKey}
                                    className="p-2 bg-panel-primary border border-border-subtle space-y-0.5"
                                  >
                                    <div className="flex items-center justify-between">
                                      <span className="font-mono text-[11px] text-fg-primary">
                                        {st.stageKey}
                                      </span>
                                      <StatusPill variant="success">{st.status}</StatusPill>
                                    </div>
                                    <pre className="font-mono text-[10px] text-fg-muted overflow-x-auto">
                                      {JSON.stringify(st.detail)}
                                    </pre>
                                  </div>
                                ))}
                              </div>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
