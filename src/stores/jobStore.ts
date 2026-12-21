import { create } from "zustand";
import { ipc, normalizeAppError } from "@/services/ipc";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useProjectStore } from "@/stores/projectStore";
import { useEngineStore } from "@/stores/engineStore";
import type { AppErrorPayload } from "@/types/ipc";
import type {
  ActiveJobCloseAction,
  CheckpointsBundle,
  JobLogEntry,
  JobLogsPage,
  JobStageState,
  PipelineJobRecord,
  SubmitPipelineJobRequest,
} from "@/types/jobs";

export type JobListFilter = "all" | "active" | "interrupted" | "failed" | "completed";
export type PipelineSubTab = "stages" | "logs" | "checkpoints";

interface JobStoreState {
  jobs: PipelineJobRecord[];
  selectedJobId: string | null;
  selectedStageIndex: number | null;
  activeSubTab: PipelineSubTab;
  jobFilter: JobListFilter;

  logsPage: JobLogsPage | null;
  loadingLogs: boolean;
  logLevelFilter: string;
  logSearch: string;

  checkpointsBundle: CheckpointsBundle | null;
  loadingCheckpoints: boolean;

  submitting: boolean;
  loadingJobs: boolean;
  error: AppErrorPayload | null;

  closeDialogOpen: boolean;
  closingInProgress: boolean;

  loadJobs: () => Promise<void>;
  selectJob: (jobId: string) => void;
  setSelectedStageIndex: (idx: number | null) => void;
  setActiveSubTab: (tab: PipelineSubTab) => void;
  setJobFilter: (filter: JobListFilter) => void;
  setLogLevelFilter: (level: string) => void;
  setLogSearch: (q: string) => void;

  submitPipelineJob: (req: SubmitPipelineJobRequest) => Promise<PipelineJobRecord | null>;
  approveAndStartJob: (jobId: string) => Promise<PipelineJobRecord | null>;
  stopJob: (jobId: string) => Promise<PipelineJobRecord | null>;
  retryJob: (jobId: string, fromCheckpoint: boolean) => Promise<PipelineJobRecord | null>;
  resumeFromCheckpoint: (checkpointId: string) => Promise<PipelineJobRecord | null>;

  loadJobLogs: (jobId: string, offset?: number) => Promise<void>;
  loadMoreLogs: () => Promise<void>;
  loadCheckpoints: () => Promise<void>;

  handleJobUpdatedEvent: (job: PipelineJobRecord) => void;
  handleJobLogEvent: (entry: JobLogEntry) => void;

  hasActiveJobs: () => boolean;
  requestCloseApp: () => Promise<void>;
  cancelCloseDialog: () => void;
  confirmActiveJobClose: (action: ActiveJobCloseAction) => Promise<void>;
  clearError: () => void;
}

function isJobActiveState(state: JobStageState): boolean {
  return state === "running" || state === "queued";
}

export const useJobStore = create<JobStoreState>((set, get) => ({
  jobs: [],
  selectedJobId: null,
  selectedStageIndex: null,
  activeSubTab: "stages",
  jobFilter: "all",

  logsPage: null,
  loadingLogs: false,
  logLevelFilter: "all",
  logSearch: "",

  checkpointsBundle: null,
  loadingCheckpoints: false,

  submitting: false,
  loadingJobs: false,
  error: null,

  closeDialogOpen: false,
  closingInProgress: false,

  loadJobs: async () => {
    set({ loadingJobs: true });
    try {
      const jobs = await ipc.listPipelineJobs(50);
      const current = get().selectedJobId;
      const validSelected =
        current && jobs.some((j) => j.jobId === current) ? current : jobs[0]?.jobId ?? null;
      set({ jobs, selectedJobId: validSelected, loadingJobs: false });

      // Notify user immediately if startup recovery found interrupted jobs
      const interruptedCount = jobs.filter((j) => j.status === "interrupted").length;
      if (interruptedCount > 0 && !current) {
        useWorkspaceStore.getState().pushNotification({
          level: "warning",
          title: "Interrupted Job Recovery Available",
          message: `${interruptedCount} job${interruptedCount === 1 ? "" : "s"} interrupted by an earlier shutdown can be resumed from saved checkpoints.`,
        });
      }
      if (validSelected) {
        void get().loadJobLogs(validSelected, 0);
      }
    } catch {
      set({ loadingJobs: false });
    }
  },

  selectJob: (jobId) => {
    set({ selectedJobId: jobId, selectedStageIndex: null });
    void get().loadJobLogs(jobId, 0);
  },

  setSelectedStageIndex: (idx) => set({ selectedStageIndex: idx }),
  setActiveSubTab: (tab) => {
    set({ activeSubTab: tab });
    if (tab === "checkpoints") {
      void get().loadCheckpoints();
    } else if (tab === "logs") {
      const jid = get().selectedJobId;
      if (jid) void get().loadJobLogs(jid, 0);
    }
  },
  setJobFilter: (filter) => set({ jobFilter: filter }),
  setLogLevelFilter: (level) => set({ logLevelFilter: level }),
  setLogSearch: (q) => set({ logSearch: q }),

  submitPipelineJob: async (req) => {
    set({ submitting: true, error: null });
    try {
      const job = await ipc.submitPipelineJob(req);
      set((s) => ({
        submitting: false,
        jobs: [job, ...s.jobs.filter((j) => j.jobId !== job.jobId)],
        selectedJobId: job.jobId,
        activeSubTab: "stages",
      }));
      useWorkspaceStore.getState().openTab("operation-progress");
      useWorkspaceStore.getState().pushNotification({
        level: job.status === "waiting_for_approval" ? "warning" : "info",
        title:
          job.status === "waiting_for_approval"
            ? `Approval Required — ${job.jobId}`
            : `Job Started — ${job.jobId}`,
        message:
          job.status === "waiting_for_approval"
            ? "Review stages and click Approve & Start in Operation Progress."
            : `Executing ${job.totalStages} read-only pipeline stage(s).`,
        diagnosticId: job.correlationId,
      });
      void get().loadJobLogs(job.jobId, 0);
      void useWorkspaceStore.getState().refreshLogs();
      return job;
    } catch (err) {
      const appErr = normalizeAppError(err);
      set({ submitting: false, error: appErr });
      useWorkspaceStore.getState().pushNotification({
        level: "error",
        title: "Job Submission Blocked",
        message: appErr.message,
        diagnosticId: appErr.diagnosticId,
      });
      return null;
    }
  },

  approveAndStartJob: async (jobId) => {
    set({ error: null });
    try {
      const job = await ipc.approveAndStartJob(jobId);
      get().handleJobUpdatedEvent(job);
      void get().loadJobLogs(job.jobId, 0);
      useWorkspaceStore.getState().pushNotification({
        level: "info",
        title: `Approved & Started — ${job.jobId}`,
        message: `Executing ${job.totalStages} verified read-only stage(s).`,
        diagnosticId: job.correlationId,
      });
      return job;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  stopJob: async (jobId) => {
    set({ error: null });
    try {
      const job = await ipc.stopPipelineJob(jobId);
      get().handleJobUpdatedEvent(job);
      void get().loadJobLogs(job.jobId, 0);
      useWorkspaceStore.getState().pushNotification({
        level: "warning",
        title: `Stop Requested — ${job.jobId}`,
        message: "Stopping active subprocess and preserving stage checkpoint.",
      });
      return job;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  retryJob: async (jobId, fromCheckpoint) => {
    set({ error: null });
    try {
      const job = await ipc.retryPipelineJob(jobId, fromCheckpoint);
      set((s) => ({
        jobs: [job, ...s.jobs.filter((j) => j.jobId !== job.jobId)],
        selectedJobId: job.jobId,
        activeSubTab: "stages",
      }));
      void get().loadJobLogs(job.jobId, 0);
      useWorkspaceStore.getState().pushNotification({
        level: "info",
        title: `Retry Started — ${job.jobId}`,
        message: fromCheckpoint
          ? "Retrying remaining stages from verified checkpoint."
          : "Retrying all pipeline stages cleanly.",
        diagnosticId: job.correlationId,
      });
      return job;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  resumeFromCheckpoint: async (checkpointId) => {
    set({ error: null });
    try {
      const job = await ipc.resumeJobFromCheckpoint(checkpointId);
      set((s) => ({
        jobs: [job, ...s.jobs.filter((j) => j.jobId !== job.jobId)],
        selectedJobId: job.jobId,
        activeSubTab: "stages",
      }));
      void get().loadJobLogs(job.jobId, 0);
      useWorkspaceStore.getState().pushNotification({
        level: "info",
        title: `Resumed from Checkpoint — ${job.jobId}`,
        message: `Skipping ${job.completedStages} verified completed stage(s).`,
        diagnosticId: job.correlationId,
      });
      return job;
    } catch (err) {
      set({ error: normalizeAppError(err) });
      return null;
    }
  },

  loadJobLogs: async (jobId, offset = 0) => {
    set({ loadingLogs: true });
    try {
      const page = await ipc.getJobLogs(jobId, offset, 100);
      set({ logsPage: page, loadingLogs: false });
    } catch {
      set({ loadingLogs: false });
    }
  },

  loadMoreLogs: async () => {
    const cur = get().logsPage;
    if (!cur || !cur.hasMore || get().loadingLogs) return;
    set({ loadingLogs: true });
    try {
      const nextOffset = cur.offset + cur.entries.length;
      const page = await ipc.getJobLogs(cur.jobId, nextOffset, cur.limit);
      set({
        logsPage: {
          ...page,
          offset: 0,
          entries: [...cur.entries, ...page.entries].slice(-500),
        },
        loadingLogs: false,
      });
    } catch {
      set({ loadingLogs: false });
    }
  },

  loadCheckpoints: async () => {
    set({ loadingCheckpoints: true });
    try {
      const bundle = await ipc.listJobCheckpoints();
      set({ checkpointsBundle: bundle, loadingCheckpoints: false });
    } catch (err) {
      set({ loadingCheckpoints: false, error: normalizeAppError(err) });
    }
  },

  handleJobUpdatedEvent: (job) => {
    set((s) => {
      const exists = s.jobs.some((j) => j.jobId === job.jobId);
      const nextJobs = exists
        ? s.jobs.map((j) => (j.jobId === job.jobId ? job : j))
        : [job, ...s.jobs];
      return {
        jobs: nextJobs,
        selectedJobId: s.selectedJobId ?? job.jobId,
      };
    });

    if (
      job.status === "completed" ||
      job.status === "failed" ||
      job.status === "cancelled" ||
      job.status === "interrupted"
    ) {
      void useWorkspaceStore.getState().refreshLogs();
      void useEngineStore.getState().loadRuns();
      const activeProject = useProjectStore.getState().activeProject;
      if (job.savedReportPath && activeProject) {
        void useProjectStore.getState().openProject(activeProject.manifestPath);
      }
    }
  },

  handleJobLogEvent: (entry) => {
    set((s) => {
      if (s.selectedJobId !== entry.jobId) return s;
      const cur = s.logsPage;
      if (!cur || cur.jobId !== entry.jobId) {
        return {
          logsPage: {
            jobId: entry.jobId,
            entries: [entry],
            totalCount: 1,
            offset: 0,
            limit: 100,
            hasMore: false,
          },
        };
      }
      if (cur.entries.some((e) => e.id === entry.id && e.seq === entry.seq)) {
        return s;
      }
      const merged = [...cur.entries, entry].slice(-500);
      return {
        logsPage: {
          ...cur,
          entries: merged,
          totalCount: Math.max(cur.totalCount + 1, merged.length),
        },
      };
    });
  },

  hasActiveJobs: () => get().jobs.some((j) => isJobActiveState(j.status)),

  requestCloseApp: async () => {
    if (get().hasActiveJobs()) {
      set({ closeDialogOpen: true });
      return;
    }
    await ipc.forceDestroyWindow();
  },

  cancelCloseDialog: () => set({ closeDialogOpen: false }),

  confirmActiveJobClose: async (action) => {
    set({ closingInProgress: true, error: null });
    try {
      await ipc.prepareCloseWithActiveJobs(action);
      set({ closeDialogOpen: false, closingInProgress: false });
      await ipc.forceDestroyWindow();
    } catch (err) {
      set({ closingInProgress: false, error: normalizeAppError(err) });
    }
  },

  clearError: () => set({ error: null }),
}));
