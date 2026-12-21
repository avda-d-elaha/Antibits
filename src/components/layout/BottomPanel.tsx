import { useMemo, useState } from "react";
import { Download, RefreshCw, ShieldCheck, X } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useJobStore } from "@/stores/jobStore";
import { useEngineStore } from "@/stores/engineStore";
import { ipc, normalizeAppError } from "@/services/ipc";
import type { BottomPanelTab } from "@/types/workspace";
import { StatusPill } from "@/components/common/StatusPill";

const TABS: { id: BottomPanelTab; label: string }[] = [
  { id: "output", label: "Output" },
  { id: "logs", label: "Logs" },
  { id: "problems", label: "Problems" },
  { id: "tasks", label: "Tasks" },
  { id: "diagnostics", label: "Diagnostics" },
  { id: "build", label: "Build Results" },
];

export function BottomPanel() {
  const activeTab = useWorkspaceStore((s) => s.activeBottomTab);
  const setActiveTab = useWorkspaceStore((s) => s.setActiveBottomTab);
  const toggleBottomPanel = useWorkspaceStore((s) => s.toggleBottomPanel);
  const logs = useWorkspaceStore((s) => s.logs);
  const refreshLogs = useWorkspaceStore((s) => s.refreshLogs);
  const engineStatus = useWorkspaceStore((s) => s.engineStatus);
  const metadata = useWorkspaceStore((s) => s.metadata);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const pushNotification = useWorkspaceStore((s) => s.pushNotification);
  const engineHealth = useEngineStore((s) => s.health);
  const engineRuns = useEngineStore((s) => s.runs);
  const openArtifact = useEngineStore((s) => s.openArtifact);
  const jobs = useJobStore((s) => s.jobs);
  const selectJob = useJobStore((s) => s.selectJob);
  const jobLogsPage = useJobStore((s) => s.logsPage);
  const jobLogs = jobLogsPage?.entries ?? [];

  const [levelFilter, setLevelFilter] = useState<string>("all");
  const [searchTerm, setSearchTerm] = useState("");
  const [exportingDiag, setExportingDiag] = useState(false);

  const liveEngineStatus = engineHealth?.status ?? engineStatus;
  const buildRelatedRuns = useMemo(
    () =>
      engineRuns.filter(
        (r) =>
          r.steps.some((st) => st.operationId === "rea_toolchains") ||
          r.summary.toLowerCase().includes("toolchain") ||
          r.summary.toLowerCase().includes("build")
      ),
    [engineRuns]
  );
  const buildRelatedJobs = useMemo(
    () =>
      jobs.filter(
        (j) =>
          j.stages.some((st) => st.operationId === "rea_toolchains") ||
          j.title.toLowerCase().includes("toolchain") ||
          j.title.toLowerCase().includes("build")
      ),
    [jobs]
  );

  const filteredLogs = useMemo(() => {
    const q = searchTerm.trim().toLowerCase();
    return logs.filter((entry) => {
      if (levelFilter !== "all" && entry.level !== levelFilter) return false;
      if (q && !entry.message.toLowerCase().includes(q) && !entry.category.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [levelFilter, logs, searchTerm]);

  const problemLogs = useMemo(
    () => logs.filter((l) => l.level === "warn" || l.level === "error"),
    [logs]
  );

  return (
    <section
      aria-label="Bottom Diagnostic Panel"
      className="h-full bg-panel-primary flex flex-col overflow-hidden"
    >
      {/* Header Tabs */}
      <div className="h-8 px-2 border-b border-border-subtle bg-panel-secondary flex items-center justify-between gap-2 shrink-0 select-none">
        <div className="flex items-center gap-0.5 overflow-x-auto min-w-0" role="tablist">
          {TABS.map((t) => {
            const active = activeTab === t.id;
            return (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setActiveTab(t.id)}
                className={`px-2 h-8 text-[12px] border-b-2 transition-colors duration-fast whitespace-nowrap shrink-0 ${
                  active
                    ? "border-accent text-fg-primary"
                    : "border-transparent text-fg-muted hover:text-fg-secondary"
                }`}
              >
                {t.label}
                {t.id === "problems" && problemLogs.length > 0 && (
                  <span className="ml-1 font-mono text-[10px] px-1 bg-status-warning/20 text-status-warning">
                    {problemLogs.length}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {activeTab === "logs" && (
            <>
              <input
                type="text"
                value={searchTerm}
                onChange={(e) => setSearchTerm(e.target.value)}
                placeholder="Filter..."
                aria-label="Filter logs"
                className="h-6 w-24 px-2 bg-app border border-border-subtle text-[11px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
              />
              <select
                value={levelFilter}
                onChange={(e) => setLevelFilter(e.target.value)}
                aria-label="Filter log level"
                className="h-6 px-1.5 bg-app border border-border-subtle text-[11px] text-fg-secondary focus:border-accent focus:outline-none"
              >
                <option value="all">All</option>
                <option value="info">Info</option>
                <option value="warn">Warn</option>
                <option value="error">Error</option>
              </select>
              <button
                type="button"
                onClick={() => void refreshLogs()}
                title="Refresh structured backend logs"
                aria-label="Refresh logs"
                className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
              >
                <RefreshCw className="h-3.5 w-3.5" />
              </button>
            </>
          )}
          <span
            className="inline-flex items-center gap-1 text-[11px] text-fg-muted font-mono"
            title="Structured Output Only — Unrestricted interactive shell is intentionally disabled by security policy."
          >
            <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
            <span className="hidden 2xl:inline">Structured Output Only</span>
          </span>
          <button
            type="button"
            onClick={toggleBottomPanel}
            aria-label="Close bottom panel"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-y-auto p-2.5 font-mono text-[12px]">
        {activeTab === "logs" && (
          <div className="space-y-1">
            {filteredLogs.length === 0 ? (
              <div className="text-fg-muted py-4 text-center font-sans">
                No log entries match the current filter.
              </div>
            ) : (
              filteredLogs.map((entry) => {
                const levelColor =
                  entry.level === "error"
                    ? "text-status-error"
                    : entry.level === "warn"
                      ? "text-status-warning"
                      : entry.level === "info"
                        ? "text-status-info"
                        : "text-fg-muted";
                const timeStr = entry.timestamp.includes("T")
                  ? entry.timestamp.split("T")[1]?.slice(0, 8)
                  : entry.timestamp;
                return (
                  <div
                    key={entry.id}
                    className="flex items-start gap-2.5 py-0.5 hover:bg-hover/40 px-1"
                  >
                    <span className="text-fg-muted shrink-0">{timeStr}</span>
                    <span className={`uppercase w-11 shrink-0 ${levelColor}`}>
                      [{entry.level}]
                    </span>
                    <span className="text-accent shrink-0">{entry.category}</span>
                    <span className="text-fg-secondary break-all">{entry.message}</span>
                  </div>
                );
              })
            )}
          </div>
        )}

        {activeTab === "output" && (
          <div className="text-fg-secondary space-y-1">
            {jobLogs.length === 0 ? (
              <>
                <div>[antibits] Structured execution channel ready (Phase 5 — Job Management).</div>
                <div className="text-fg-muted">
                  Interactive system shell access is disabled by security policy. Submit a pipeline
                  job to stream structured stage output here.
                </div>
              </>
            ) : (
              jobLogs.slice(-80).map((entry) => (
                <div key={`${entry.id}-${entry.seq}`} className="flex items-start gap-2 py-0.5">
                  <span className="text-fg-muted shrink-0">#{entry.seq}</span>
                  <span className="text-accent shrink-0">[{entry.category}]</span>
                  <span className="text-fg-secondary break-all">{entry.message}</span>
                </div>
              ))
            )}
          </div>
        )}

        {activeTab === "problems" && (
          <div className="space-y-1">
            {problemLogs.length === 0 ? (
              <div className="text-fg-muted py-4 text-center font-sans">
                No warnings or errors detected in this session.
              </div>
            ) : (
              problemLogs.map((p) => (
                <div key={p.id} className="flex items-center gap-2 py-1 border-b border-border-subtle/50">
                  <StatusPill variant={p.level === "error" ? "error" : "warning"}>
                    {p.level.toUpperCase()}
                  </StatusPill>
                  <span className="text-fg-primary font-sans">{p.message}</span>
                  {p.correlationId && (
                    <span className="ml-auto text-[11px] text-fg-muted">{p.correlationId}</span>
                  )}
                </div>
              ))
            )}
          </div>
        )}

        {activeTab === "tasks" && (
          <div className="space-y-1.5 font-sans">
            {jobs.length === 0 ? (
              <div className="text-fg-muted py-4 text-center">
                No pipeline jobs submitted yet. Use Execution Plan -&gt; Submit to Job Pipeline.
              </div>
            ) : (
              jobs.slice(0, 12).map((job) => (
                <button
                  key={job.jobId}
                  type="button"
                  onClick={() => {
                    selectJob(job.jobId);
                    openTab("operation-progress");
                  }}
                  className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 bg-panel-secondary border border-border-subtle hover:bg-hover text-left text-[12px]"
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <span className="font-mono text-[11px] text-fg-primary shrink-0">
                      {job.jobId}
                    </span>
                    <span className="text-fg-secondary truncate">{job.title}</span>
                  </div>
                  <div className="flex items-center gap-2 shrink-0">
                    <span className="font-mono text-[11px] text-fg-muted">
                      {job.completedStages}/{job.totalStages} stages
                    </span>
                    <StatusPill
                      variant={
                        job.status === "completed"
                          ? "success"
                          : job.status === "failed"
                            ? "error"
                            : job.status === "running" || job.status === "queued"
                              ? "info"
                              : "warning"
                      }
                    >
                      {job.status}
                    </StatusPill>
                  </div>
                </button>
              ))
            )}
          </div>
        )}

        {activeTab === "diagnostics" && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-2 font-sans text-secondary">
            <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-1">
              <div className="flex items-center justify-between gap-2">
                <span className="text-fg-primary font-medium">Live Engine Bridge</span>
                <StatusPill
                  variant={
                    liveEngineStatus?.state === "connected_read_only" ? "success" : "warning"
                  }
                >
                  {liveEngineStatus?.state ?? "disconnected"}
                </StatusPill>
              </div>
              <div className="text-fg-muted text-[11px]">
                {liveEngineStatus?.summary ?? "Check Engine Health to connect."}
              </div>
              {engineHealth && (
                <div className="font-mono text-[10px] text-fg-muted">
                  Correlation: {engineHealth.correlationId} · Latency: {engineHealth.latencyMs} ms
                </div>
              )}
            </div>
            <div className="p-2.5 bg-panel-secondary border border-border-subtle space-y-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-fg-primary font-medium">
                  Core Persistence &amp; Integrity
                </span>
                <button
                  type="button"
                  disabled={exportingDiag}
                  onClick={async () => {
                    setExportingDiag(true);
                    try {
                      const res = await ipc.exportSupportDiagnostics();
                      pushNotification({
                        level: "success",
                        title: "Support Diagnostics Exported",
                        message: `Saved redacted bundle (${res.sizeBytes} B) to ${res.outputPath}`,
                      });
                      void refreshLogs();
                    } catch (err) {
                      const e = normalizeAppError(err);
                      pushNotification({
                        level: "error",
                        title: "Diagnostics Export Failed",
                        message: e.message,
                      });
                    } finally {
                      setExportingDiag(false);
                    }
                  }}
                  className="inline-flex items-center gap-1 px-2 py-0.5 border border-border-subtle bg-panel-primary text-[11px] text-fg-primary hover:bg-hover disabled:opacity-50"
                >
                  <Download className="h-3 w-3 text-accent" />
                  {exportingDiag ? "Exporting..." : "Export Diagnostics"}
                </button>
              </div>
              <div
                className="text-fg-secondary font-mono text-[11px] truncate"
                title={metadata?.databasePath}
              >
                {metadata?.databasePath ?? "Initializing..."}
              </div>
              <div className="text-fg-muted text-[11px]">
                SQLite WAL Schema v{metadata?.schemaVersion ?? 7} ·{" "}
                {metadata?.dbIntegrityOk === false ? "Integrity Warning" : "PRAGMA quick_check OK"} ·
                SHA-256 Audit Hash Chain &amp; DPAPI Vault active.
              </div>
            </div>
          </div>
        )}

        {activeTab === "build" && (
          <div className="space-y-1.5 font-sans">
            {buildRelatedJobs.length === 0 && buildRelatedRuns.length === 0 ? (
              <div className="py-3 text-center space-y-2">
                <div className="text-fg-muted text-[12px]">
                  No toolchain or build verification runs recorded in this workspace yet.
                </div>
                <button
                  type="button"
                  onClick={() => openTab("execution-plan")}
                  className="px-2.5 py-1 border border-border-subtle bg-panel-secondary text-[12px] text-fg-primary hover:bg-hover"
                >
                  Open Execution Plan -&gt; Build &amp; Toolchain Audit
                </button>
              </div>
            ) : (
              <>
                {buildRelatedJobs.slice(0, 6).map((job) => (
                  <button
                    key={job.jobId}
                    type="button"
                    onClick={() => {
                      selectJob(job.jobId);
                      openTab("operation-progress");
                    }}
                    className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 bg-panel-secondary border border-border-subtle hover:bg-hover text-left text-[12px]"
                  >
                    <span className="truncate text-fg-primary">
                      <span className="font-mono text-[11px] text-accent mr-2">{job.jobId}</span>
                      {job.title}
                    </span>
                    <StatusPill variant={job.status === "completed" ? "success" : "info"}>
                      {job.status}
                    </StatusPill>
                  </button>
                ))}
                {buildRelatedRuns.slice(0, 6).map((run) => (
                  <button
                    key={run.runId}
                    type="button"
                    onClick={() => {
                      openTab("reports");
                      void openArtifact(`run::${run.runId}`);
                    }}
                    className="w-full flex items-center justify-between gap-2 px-2.5 py-1.5 bg-panel-secondary border border-border-subtle hover:bg-hover text-left text-[12px]"
                  >
                    <span className="truncate text-fg-primary">
                      <span className="font-mono text-[11px] text-fg-muted mr-2">{run.runId}</span>
                      {run.summary}
                    </span>
                    <StatusPill variant={run.status === "completed" ? "success" : "warning"}>
                      {run.status}
                    </StatusPill>
                  </button>
                ))}
              </>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
