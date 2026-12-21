import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  Bot,
  CheckCircle2,
  Database,
  FileCode2,
  FlaskConical,
  GitCompare,
  Hammer,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
} from "lucide-react";
import { ipc } from "@/services/ipc";
import { useAiStore } from "@/stores/aiStore";
import { useCleanRoomStore } from "@/stores/cleanroomStore";
import { useProjectStore } from "@/stores/projectStore";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";

type CleanRoomSubTab = "registry" | "sandbox" | "spec" | "build";

export function CleanRoomWorkbenchView() {
  const {
    scanningRegistry,
    activeRegistrySnapshot,
    registrySnapshots,
    registryDiff,
    preparingTrace,
    launchingTrace,
    parsingTrace,
    traceSessions,
    activeTraceSessionId,
    traceDiff,
    scaffolding,
    building,
    workspaces,
    activeWorkspaceId,
    lastBuild,
    error,
    loadInitial,
    scanRegistry,
    diffRegistry,
    prepareTrace,
    launchTrace,
    parseTrace,
    diffTraces,
    selectTraceSession,
    generateSpecAndScaffold,
    buildAndVerify,
    selectWorkspace,
    clearError,
  } = useCleanRoomStore();

  const activeProject = useProjectStore((s) => s.activeProject);
  const activeInspected = useWorkspaceStore((s) => s.activeInspectedPath);
  const setDraftPrompt = useAiStore((s) => s.setDraftPrompt);
  const assistantVisible = useWorkspaceStore((s) => s.assistantVisible);
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);

  const [subTab, setSubTab] = useState<CleanRoomSubTab>("registry");

  // Registry tab state
  const [snapLabel, setSnapLabel] = useState("");
  const [appFilter, setAppFilter] = useState("");
  const [baseSnapId, setBaseSnapId] = useState("");
  const [currSnapId, setCurrSnapId] = useState("");

  // Sandbox trace tab state
  const defaultTarget =
    activeInspected?.normalizedPath ??
    activeProject?.manifest.inputs.find((i) => !i.isDirectory)?.normalizedPath ??
    "";
  const [traceTargetPath, setTraceTargetPath] = useState(defaultTarget);
  const [sandboxApproved, setSandboxApproved] = useState(false);
  const [traceCsvPath, setTraceCsvPath] = useState("");
  const [traceProcFilter, setTraceProcFilter] = useState("");
  const [diffBaseTraceId, setDiffBaseTraceId] = useState("");
  const [diffCompTraceId, setDiffCompTraceId] = useState("");

  // Wall-1 / Wall-2 Spec & Scaffold tab state
  const [specProjectName, setSpecProjectName] = useState("CleanRoomModule");
  const [specTargetPath, setSpecTargetPath] = useState(defaultTarget);
  const [specLanguage, setSpecLanguage] = useState<"rust" | "c_cmake">("c_cmake");
  const [specTraceId, setSpecTraceId] = useState("");

  // Build & Verify approval gate
  const [buildApproved, setBuildApproved] = useState(false);

  useEffect(() => {
    void loadInitial();
  }, [loadInitial]);

  useEffect(() => {
    if (defaultTarget && !traceTargetPath) setTraceTargetPath(defaultTarget);
    if (defaultTarget && !specTargetPath) setSpecTargetPath(defaultTarget);
  }, [defaultTarget, specTargetPath, traceTargetPath]);

  const activeTrace = useMemo(
    () => traceSessions.find((s) => s.sessionId === activeTraceSessionId) ?? traceSessions[0] ?? null,
    [activeTraceSessionId, traceSessions]
  );

  const activeWorkspace = useMemo(
    () => workspaces.find((w) => w.workspaceId === activeWorkspaceId) ?? workspaces[0] ?? null,
    [activeWorkspaceId, workspaces]
  );

  const filteredApps = useMemo(() => {
    const apps = activeRegistrySnapshot?.apps ?? [];
    const q = appFilter.trim().toLowerCase();
    if (!q) return apps.slice(0, 120);
    return apps
      .filter(
        (a) =>
          a.displayName.toLowerCase().includes(q) ||
          (a.publisher ?? "").toLowerCase().includes(q) ||
          (a.installLocation ?? "").toLowerCase().includes(q)
      )
      .slice(0, 120);
  }, [activeRegistrySnapshot, appFilter]);

  const parsedTraces = useMemo(
    () => traceSessions.filter((s) => s.summary !== null),
    [traceSessions]
  );

  const handleBrowseBinary = async (setter: (p: string) => void) => {
    const picked = await ipc.browseFileOrFolder(false);
    if (picked) setter(picked);
  };

  const handleSendSpecToLocalAi = () => {
    if (!activeWorkspace) return;
    setDraftPrompt(activeWorkspace.spec.wall2AiPromptMarkdown);
    if (!assistantVisible) toggleAssistant();
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Header */}
      <div className="px-6 py-3.5 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <FlaskConical className="h-4 w-4 text-accent" />
            <h1 className="text-section font-semibold text-fg-primary">
              Clean-Room &amp; Behavioral Trace Workbench
            </h1>
            <StatusPill variant="info">Observe → Diff → Spec → Build &amp; Verify</StatusPill>
          </div>
          <p className="text-[12px] text-fg-muted">
            Inspect app registry footprints, run hardware-isolated Sandbox traces, diff behaviors, and scaffold verified clean-room code without altering original files.
          </p>
        </div>

        <div className="flex items-center gap-1 border border-border-subtle bg-panel-primary p-0.5">
          {(
            [
              { id: "registry", label: "1. Registry Footprint", icon: Database },
              { id: "sandbox", label: "2. Sandbox Trace & Diff", icon: Activity },
              { id: "spec", label: "3. Two-Wall Spec & Scaffold", icon: FileCode2 },
              { id: "build", label: "4. Build & Verify Clone", icon: Hammer },
            ] as const
          ).map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={subTab === id}
              onClick={() => setSubTab(id)}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 text-[12px] transition-colors duration-fast ${
                subTab === id
                  ? "bg-accent text-white"
                  : "text-fg-secondary hover:text-fg-primary hover:bg-hover"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {label}
            </button>
          ))}
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-6">
        <div className="max-w-6xl mx-auto space-y-5">
          {error && <ErrorBanner error={error} onDismiss={clearError} />}

          {/* TAB 1: REGISTRY & APP FOOTPRINT */}
          {subTab === "registry" && (
            <div className="space-y-4">
              <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-section font-semibold text-fg-primary">
                      Read-Only Installed Applications &amp; App Paths Registry Inspector
                    </h2>
                    <p className="text-[12px] text-fg-muted">
                      Uses native Win32 <code>advapi32.dll</code> FFI (zero PowerShell, zero credential hives). Capture Before &amp; After snapshots to diff application footprints.
                    </p>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      type="text"
                      value={snapLabel}
                      onChange={(e) => setSnapLabel(e.target.value)}
                      placeholder="Snapshot label (e.g. Baseline)..."
                      aria-label="Registry snapshot label"
                      className="h-8 px-2.5 bg-app border border-border-subtle text-[12px] text-fg-primary w-52 focus:border-accent focus:outline-none"
                    />
                    <button
                      type="button"
                      disabled={scanningRegistry}
                      onClick={() => void scanRegistry(snapLabel || undefined)}
                      className="inline-flex items-center gap-1.5 px-3.5 h-8 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
                    >
                      <RefreshCw className={`h-3.5 w-3.5 ${scanningRegistry ? "animate-spin" : ""}`} />
                      {scanningRegistry ? "Scanning..." : "Scan Installed Apps & Registry"}
                    </button>
                  </div>
                </div>

                {registrySnapshots.length >= 2 && (
                  <div className="pt-3 border-t border-border-subtle flex flex-wrap items-center gap-2 text-[12px]">
                    <GitCompare className="h-3.5 w-3.5 text-accent" />
                    <span className="text-fg-secondary font-medium">Snapshot Diff:</span>
                    <select
                      aria-label="Baseline registry snapshot"
                      value={baseSnapId || registrySnapshots[1]?.snapshotId || ""}
                      onChange={(e) => setBaseSnapId(e.target.value)}
                      className="h-7 px-2 bg-app border border-border-subtle text-fg-primary"
                    >
                      {registrySnapshots.map((s) => (
                        <option key={s.snapshotId} value={s.snapshotId}>
                          {s.label} ({s.appCount} apps)
                        </option>
                      ))}
                    </select>
                    <span className="text-fg-muted">→</span>
                    <select
                      aria-label="Current registry snapshot"
                      value={currSnapId || registrySnapshots[0]?.snapshotId || ""}
                      onChange={(e) => setCurrSnapId(e.target.value)}
                      className="h-7 px-2 bg-app border border-border-subtle text-fg-primary"
                    >
                      {registrySnapshots.map((s) => (
                        <option key={s.snapshotId} value={s.snapshotId}>
                          {s.label} ({s.appCount} apps)
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      onClick={() =>
                        void diffRegistry(
                          baseSnapId || registrySnapshots[1]!.snapshotId,
                          currSnapId || registrySnapshots[0]!.snapshotId
                        )
                      }
                      className="px-3 h-7 border border-accent/60 bg-accent-muted text-fg-primary hover:bg-accent hover:text-white"
                    >
                      Compare Snapshots
                    </button>
                  </div>
                )}

                {registryDiff && (
                  <div className="p-3 bg-panel-primary border border-accent/40 space-y-1.5 text-[12px]">
                    <div className="font-medium text-fg-primary">{registryDiff.summary}</div>
                    {registryDiff.addedApps.length > 0 && (
                      <div className="font-mono text-status-success">
                        + Added: {registryDiff.addedApps.map((a) => a.displayName).join(", ")}
                      </div>
                    )}
                    {registryDiff.removedApps.length > 0 && (
                      <div className="font-mono text-status-error">
                        - Removed: {registryDiff.removedApps.map((a) => a.displayName).join(", ")}
                      </div>
                    )}
                    {registryDiff.modifiedApps.length > 0 && (
                      <div className="font-mono text-status-warning">
                        ~ Modified: {registryDiff.modifiedApps.map((a) => a.displayName).join(", ")}
                      </div>
                    )}
                  </div>
                )}
              </div>

              {activeRegistrySnapshot && (
                <div className="space-y-2.5">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2 font-mono text-[11px] text-fg-secondary">
                      <StatusPill variant="success">
                        {activeRegistrySnapshot.totalApps} Apps
                      </StatusPill>
                      <StatusPill variant="neutral">
                        {activeRegistrySnapshot.totalAppPaths} App Paths
                      </StatusPill>
                      <span>SHA-256: {activeRegistrySnapshot.sha256.slice(0, 16)}...</span>
                    </div>
                    <div className="relative w-64">
                      <Search className="h-3.5 w-3.5 text-fg-muted absolute left-2.5 top-2" />
                      <input
                        type="text"
                        value={appFilter}
                        onChange={(e) => setAppFilter(e.target.value)}
                        placeholder="Filter installed apps or paths..."
                        aria-label="Filter installed apps"
                        className="w-full h-7 pl-8 pr-2 bg-app border border-border-subtle text-[12px] text-fg-primary focus:border-accent focus:outline-none"
                      />
                    </div>
                  </div>

                  <div className="border border-border-subtle overflow-x-auto max-h-[380px] overflow-y-auto">
                    <table className="w-full text-left border-collapse text-[12px]">
                      <thead className="sticky top-0 bg-panel-secondary border-b border-border-subtle text-[11px] uppercase text-fg-muted">
                        <tr>
                          <th className="py-2 px-2.5">Application</th>
                          <th className="py-2 px-2.5">Version</th>
                          <th className="py-2 px-2.5">Hive</th>
                          <th className="py-2 px-2.5">Install Location</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border-subtle">
                        {filteredApps.map((app) => (
                          <tr key={app.id} className="hover:bg-hover/40">
                            <td className="py-1.5 px-2.5">
                              <div className="font-medium text-fg-primary">{app.displayName}</div>
                              <div className="text-[11px] text-fg-muted">{app.publisher ?? "—"}</div>
                            </td>
                            <td className="py-1.5 px-2.5 font-mono text-[11px] text-fg-secondary whitespace-nowrap">
                              {app.displayVersion ?? "—"}
                            </td>
                            <td className="py-1.5 px-2.5 font-mono text-[11px] text-fg-muted whitespace-nowrap">
                              {app.hive}
                            </td>
                            <td className="py-1.5 px-2.5 font-mono text-[11px] text-fg-secondary break-all">
                              {app.installLocation ?? app.registryKey}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}
            </div>
          )}

          {/* TAB 2: ISOLATED WINDOWS SANDBOX TRACE & DIFFERENTIAL TRACING */}
          {subTab === "sandbox" && (
            <div className="space-y-4">
              <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 className="text-section font-semibold text-fg-primary">
                      Hardware-Isolated Windows Sandbox Behavioral Trace
                    </h2>
                    <p className="text-[12px] text-fg-muted">
                      Generates a strict <code>.wsb</code> bundle (<code>Networking=Disable</code>, <code>Input=ReadOnly</code>, Sysinternals <code>Procmon64</code> staged) to record every file, DLL, and registry key accessed at runtime without executing on your host.
                    </p>
                  </div>
                  <StatusPill variant="success">Host Execution Forbidden</StatusPill>
                </div>

                <div className="flex flex-wrap gap-2">
                  <input
                    type="text"
                    value={traceTargetPath}
                    onChange={(e) => setTraceTargetPath(e.target.value)}
                    placeholder="Absolute path to target .exe or .dll..."
                    aria-label="Sandbox trace target binary path"
                    className="flex-1 min-w-[260px] h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                  />
                  <button
                    type="button"
                    onClick={() => void handleBrowseBinary(setTraceTargetPath)}
                    className="px-3 h-8 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover"
                  >
                    Browse...
                  </button>
                  <button
                    type="button"
                    disabled={preparingTrace || !traceTargetPath.trim()}
                    onClick={() => void prepareTrace(traceTargetPath)}
                    className="inline-flex items-center gap-1.5 px-3.5 h-8 bg-accent text-white text-secondary font-medium hover:opacity-90 disabled:opacity-40"
                  >
                    <Activity className="h-3.5 w-3.5" />
                    {preparingTrace ? "Preparing..." : "Prepare Isolated .wsb Session"}
                  </button>
                </div>
              </div>

              {activeTrace && (
                <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3 text-[12px]">
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-fg-primary">
                        Session {activeTrace.sessionId} — {activeTrace.targetFileName}
                      </span>
                      <StatusPill variant={activeTrace.status === "parsed" ? "success" : "info"}>
                        {activeTrace.status}
                      </StatusPill>
                      <StatusPill variant="neutral">
                        Procmon64: {activeTrace.procmonStaged ? "Staged" : "Manual"}
                      </StatusPill>
                    </div>
                    {traceSessions.length > 1 && (
                      <select
                        aria-label="Select trace session"
                        value={activeTrace.sessionId}
                        onChange={(e) => selectTraceSession(e.target.value)}
                        className="h-7 px-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-primary"
                      >
                        {traceSessions.map((s) => (
                          <option key={s.sessionId} value={s.sessionId}>
                            {s.sessionId} · {s.targetFileName} ({s.status})
                          </option>
                        ))}
                      </select>
                    )}
                  </div>

                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2 font-mono text-[11px]">
                    <div>
                      <span className="text-fg-muted">WSB Config: </span>
                      <span className="text-fg-secondary break-all">{activeTrace.wsbPath}</span>
                    </div>
                    <div>
                      <span className="text-fg-muted">Output Folder: </span>
                      <span className="text-fg-secondary break-all">{activeTrace.outputDir}</span>
                    </div>
                  </div>

                  {/* Explicit approval gate to launch Windows Sandbox */}
                  <div className="p-3 bg-panel-primary border border-border-subtle flex flex-wrap items-center justify-between gap-2">
                    <label className="inline-flex items-center gap-2 text-fg-secondary cursor-pointer">
                      <input
                        type="checkbox"
                        checked={sandboxApproved}
                        onChange={(e) => setSandboxApproved(e.target.checked)}
                      />
                      <span>
                        I approve launching isolated <code>WindowsSandbox.exe</code> (Networking disabled, original files read-only).
                      </span>
                    </label>
                    <button
                      type="button"
                      disabled={!sandboxApproved || launchingTrace}
                      onClick={() => void launchTrace(activeTrace.sessionId, sandboxApproved)}
                      className="inline-flex items-center gap-1.5 px-3 py-1 bg-accent text-white font-medium hover:opacity-90 disabled:opacity-40"
                    >
                      <Play className="h-3.5 w-3.5" />
                      {launchingTrace ? "Launching..." : "Launch Windows Sandbox"}
                    </button>
                  </div>

                  {/* Parse Procmon CSV / JSON trace output */}
                  <div className="flex flex-wrap gap-2 items-center">
                    <input
                      type="text"
                      value={traceCsvPath}
                      onChange={(e) => setTraceCsvPath(e.target.value)}
                      placeholder={`${activeTrace.outputDir}\\trace.csv`}
                      aria-label="Procmon CSV or JSON trace path"
                      className="flex-1 min-w-[220px] h-8 px-2.5 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                    />
                    <input
                      type="text"
                      value={traceProcFilter}
                      onChange={(e) => setTraceProcFilter(e.target.value)}
                      placeholder="Process filter (optional)..."
                      aria-label="Process name filter"
                      className="w-44 h-8 px-2.5 bg-app border border-border-subtle text-[12px] text-fg-primary"
                    />
                    <button
                      type="button"
                      disabled={parsingTrace}
                      onClick={() =>
                        void parseTrace(
                          activeTrace.sessionId,
                          traceCsvPath.trim() || `${activeTrace.outputDir}\\trace.csv`,
                          traceProcFilter || undefined
                        )
                      }
                      className="px-3 h-8 border border-accent/60 bg-accent-muted text-fg-primary hover:bg-accent hover:text-white disabled:opacity-40"
                    >
                      {parsingTrace ? "Parsing..." : "Parse Trace Output"}
                    </button>
                  </div>

                  {activeTrace.summary && (
                    <div className="grid grid-cols-1 md:grid-cols-3 gap-3 pt-2">
                      <div className="p-2.5 bg-panel-primary border border-border-subtle">
                        <div className="font-medium text-fg-primary mb-1">
                          Files Read ({activeTrace.summary.filesRead.length}) / Written ({activeTrace.summary.filesWritten.length})
                        </div>
                        <div className="font-mono text-[11px] text-fg-secondary max-h-36 overflow-y-auto space-y-0.5">
                          {activeTrace.summary.filesRead.slice(0, 20).map((f) => (
                            <div key={f} className="truncate">R: {f}</div>
                          ))}
                          {activeTrace.summary.filesWritten.slice(0, 20).map((f) => (
                            <div key={f} className="truncate text-status-warning">W: {f}</div>
                          ))}
                        </div>
                      </div>
                      <div className="p-2.5 bg-panel-primary border border-border-subtle">
                        <div className="font-medium text-fg-primary mb-1">
                          DLLs Loaded ({activeTrace.summary.dllsLoaded.length})
                        </div>
                        <div className="font-mono text-[11px] text-fg-secondary max-h-36 overflow-y-auto space-y-0.5">
                          {activeTrace.summary.dllsLoaded.slice(0, 25).map((d) => (
                            <div key={d} className="truncate">{d}</div>
                          ))}
                        </div>
                      </div>
                      <div className="p-2.5 bg-panel-primary border border-border-subtle">
                        <div className="font-medium text-fg-primary mb-1">
                          Registry Read ({activeTrace.summary.registryKeysRead.length}) / Written ({activeTrace.summary.registryKeysWritten.length})
                        </div>
                        <div className="font-mono text-[11px] text-fg-secondary max-h-36 overflow-y-auto space-y-0.5">
                          {activeTrace.summary.registryKeysRead.slice(0, 20).map((k) => (
                            <div key={k} className="truncate">R: {k}</div>
                          ))}
                          {activeTrace.summary.registryKeysWritten.slice(0, 20).map((k) => (
                            <div key={k} className="truncate text-status-warning">W: {k}</div>
                          ))}
                        </div>
                      </div>
                    </div>
                  )}
                </div>
              )}

              {parsedTraces.length >= 2 && (
                <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3 text-[12px]">
                  <div className="flex flex-wrap items-center gap-2">
                    <GitCompare className="h-4 w-4 text-accent" />
                    <span className="font-semibold text-fg-primary">
                      Differential Tracing (Compare Run A vs Run B)
                    </span>
                    <select
                      aria-label="Baseline trace session"
                      value={diffBaseTraceId || parsedTraces[1]!.sessionId}
                      onChange={(e) => setDiffBaseTraceId(e.target.value)}
                      className="h-7 px-2 bg-app border border-border-subtle font-mono text-[11px]"
                    >
                      {parsedTraces.map((s) => (
                        <option key={s.sessionId} value={s.sessionId}>
                          {s.sessionId} ({s.targetFileName})
                        </option>
                      ))}
                    </select>
                    <span className="text-fg-muted">→</span>
                    <select
                      aria-label="Comparison trace session"
                      value={diffCompTraceId || parsedTraces[0]!.sessionId}
                      onChange={(e) => setDiffCompTraceId(e.target.value)}
                      className="h-7 px-2 bg-app border border-border-subtle font-mono text-[11px]"
                    >
                      {parsedTraces.map((s) => (
                        <option key={s.sessionId} value={s.sessionId}>
                          {s.sessionId} ({s.targetFileName})
                        </option>
                      ))}
                    </select>
                    <button
                      type="button"
                      onClick={() =>
                        void diffTraces(
                          diffBaseTraceId || parsedTraces[1]!.sessionId,
                          diffCompTraceId || parsedTraces[0]!.sessionId
                        )
                      }
                      className="px-3 h-7 bg-accent text-white font-medium hover:opacity-90"
                    >
                      Diff Traces
                    </button>
                  </div>
                  {traceDiff && (
                    <div className="p-3 bg-panel-primary border border-accent/40 space-y-1 font-mono text-[11px]">
                      <div className="text-fg-primary">{traceDiff.summary}</div>
                      {traceDiff.newFilesWritten.length > 0 && (
                        <div className="text-status-warning">
                          + New Files Written: {traceDiff.newFilesWritten.join(", ")}
                        </div>
                      )}
                      {traceDiff.newDllsLoaded.length > 0 && (
                        <div className="text-status-info">
                          + New DLLs Loaded: {traceDiff.newDllsLoaded.join(", ")}
                        </div>
                      )}
                      {traceDiff.newRegistryWritten.length > 0 && (
                        <div className="text-status-success">
                          + New Registry Writes: {traceDiff.newRegistryWritten.join(", ")}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          {/* TAB 3: WALL-1 SPEC & WALL-2 ISOLATED CLEAN-ROOM SCAFFOLD */}
          {subTab === "spec" && (
            <div className="space-y-4">
              <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3">
                <h2 className="text-section font-semibold text-fg-primary">
                  Two-Wall Clean-Room Specification &amp; Isolated Project Scaffold
                </h2>
                <p className="text-[12px] text-fg-muted">
                  <strong>Wall 1</strong> synthesizes a read-only behavioral &amp; interface specification (<code>CLEANROOM_SPEC.md</code> + <code>golden_tests.json</code>). <strong>Wall 2</strong> creates a brand-new isolated Rust or C11/CMake project directory completely separate from the original files.
                </p>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5 text-[12px]">
                  <label className="space-y-1">
                    <span className="text-fg-muted text-[11px]">Clean-Room Project Name</span>
                    <input
                      type="text"
                      value={specProjectName}
                      onChange={(e) => setSpecProjectName(e.target.value)}
                      aria-label="Clean-room project name"
                      className="w-full h-8 px-2.5 bg-app border border-border-subtle text-fg-primary"
                    />
                  </label>
                  <label className="space-y-1">
                    <span className="text-fg-muted text-[11px]">Scaffold Language &amp; Toolchain</span>
                    <select
                      aria-label="Clean-room scaffold language"
                      value={specLanguage}
                      onChange={(e) => setSpecLanguage(e.target.value as "rust" | "c_cmake")}
                      className="w-full h-8 px-2.5 bg-app border border-border-subtle text-fg-primary"
                    >
                      <option value="c_cmake">C11 + CMake (WSL2 MinGW-w64 PE32+)</option>
                      <option value="rust">Rust + Cargo (Windows Native PE32+)</option>
                    </select>
                  </label>
                  <div className="md:col-span-2 flex flex-wrap gap-2 items-end">
                    <label className="flex-1 min-w-[260px] space-y-1">
                      <span className="text-fg-muted text-[11px]">Original Reference Target (Read-Only)</span>
                      <input
                        type="text"
                        value={specTargetPath}
                        onChange={(e) => setSpecTargetPath(e.target.value)}
                        placeholder="C:\Workspace\Input\sample.dll"
                        aria-label="Clean-room target binary path"
                        className="w-full h-8 px-2.5 bg-app border border-border-subtle font-mono text-fg-primary"
                      />
                    </label>
                    <button
                      type="button"
                      onClick={() => void handleBrowseBinary(setSpecTargetPath)}
                      className="px-3 h-8 border border-border-subtle bg-panel-primary text-fg-primary hover:bg-hover"
                    >
                      Browse...
                    </button>
                    {parsedTraces.length > 0 && (
                      <select
                        aria-label="Attach sandbox trace summary"
                        value={specTraceId}
                        onChange={(e) => setSpecTraceId(e.target.value)}
                        className="h-8 px-2 bg-app border border-border-subtle font-mono text-[11px]"
                      >
                        <option value="">No Sandbox Trace Attached</option>
                        {parsedTraces.map((t) => (
                          <option key={t.sessionId} value={t.sessionId}>
                            Trace: {t.sessionId}
                          </option>
                        ))}
                      </select>
                    )}
                    <button
                      type="button"
                      disabled={scaffolding || !specTargetPath.trim() || !specProjectName.trim()}
                      onClick={() =>
                        void generateSpecAndScaffold({
                          projectName: specProjectName,
                          targetPath: specTargetPath,
                          language: specLanguage,
                          traceSessionId: specTraceId || null,
                        })
                      }
                      className="inline-flex items-center gap-1.5 px-3.5 h-8 bg-accent text-white font-medium hover:opacity-90 disabled:opacity-40"
                    >
                      <FileCode2 className="h-3.5 w-3.5" />
                      {scaffolding ? "Generating..." : "Generate Spec & Clean-Room Scaffold"}
                    </button>
                  </div>
                </div>
              </div>

              {activeWorkspace && (
                <div className="p-4 bg-panel-secondary border border-border-subtle space-y-3 text-[12px]">
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-fg-primary">
                        {activeWorkspace.name} ({activeWorkspace.workspaceId})
                      </span>
                      <StatusPill variant="success">Original Files Untouched</StatusPill>
                      <StatusPill variant="neutral">{activeWorkspace.language}</StatusPill>
                    </div>
                    <div className="flex items-center gap-2">
                      <button
                        type="button"
                        onClick={handleSendSpecToLocalAi}
                        className="inline-flex items-center gap-1.5 px-3 py-1 border border-accent/60 bg-accent-muted text-fg-primary hover:bg-accent hover:text-white"
                      >
                        <Bot className="h-3.5 w-3.5" />
                        Send Wall-2 Spec to Local AI
                      </button>
                      <button
                        type="button"
                        onClick={() => setSubTab("build")}
                        className="inline-flex items-center gap-1.5 px-3 py-1 bg-accent text-white font-medium hover:opacity-90"
                      >
                        <Hammer className="h-3.5 w-3.5" />
                        Go to Build &amp; Verify
                      </button>
                    </div>
                  </div>

                  <div className="font-mono text-[11px] text-fg-secondary break-all">
                    Isolated Workspace: <span className="text-fg-primary">{activeWorkspace.workspaceDir}</span>
                    <br />
                    Generated Files: {activeWorkspace.generatedFiles.join(", ")}
                  </div>

                  <pre className="p-3 bg-app border border-border-subtle font-mono text-[11px] text-fg-secondary whitespace-pre-wrap max-h-72 overflow-y-auto">
                    {activeWorkspace.spec.specMarkdown}
                  </pre>
                </div>
              )}
            </div>
          )}

          {/* TAB 4: CONTROLLED BUILD & EQUIVALENCE VERIFICATION */}
          {subTab === "build" && (
            <div className="space-y-4">
              {!activeWorkspace ? (
                <div className="p-6 bg-panel-secondary border border-border-subtle text-center text-secondary text-fg-muted">
                  Generate a clean-room workspace in Step 3 first to compile and verify equivalence.
                </div>
              ) : (
                <div className="p-4 bg-panel-secondary border border-border-subtle space-y-4 text-[12px]">
                  <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle pb-2.5">
                    <div>
                      <h2 className="text-section font-semibold text-fg-primary">
                        Controlled Clean-Room Compilation &amp; Structural Equivalence Check
                      </h2>
                      <div className="font-mono text-[11px] text-fg-muted">
                        Workspace: {activeWorkspace.workspaceDir}
                      </div>
                    </div>
                    {workspaces.length > 1 && (
                      <select
                        aria-label="Select clean-room workspace"
                        value={activeWorkspace.workspaceId}
                        onChange={(e) => selectWorkspace(e.target.value)}
                        className="h-7 px-2 bg-app border border-border-subtle font-mono text-[11px]"
                      >
                        {workspaces.map((w) => (
                          <option key={w.workspaceId} value={w.workspaceId}>
                            {w.name} ({w.workspaceId})
                          </option>
                        ))}
                      </select>
                    )}
                  </div>

                  <div className="p-3 bg-panel-primary border border-border-subtle flex flex-wrap items-center justify-between gap-2">
                    <label className="inline-flex items-center gap-2 text-fg-secondary cursor-pointer">
                      <input
                        type="checkbox"
                        checked={buildApproved}
                        onChange={(e) => setBuildApproved(e.target.checked)}
                      />
                      <span>
                        I approve compiling this isolated clean-room scaffold using local{" "}
                        <code>
                          {activeWorkspace.language === "rust"
                            ? "cargo build --release"
                            : "WSL2 x86_64-w64-mingw32-gcc"}
                        </code>
                        .
                      </span>
                    </label>
                    <button
                      type="button"
                      disabled={!buildApproved || building}
                      onClick={() => void buildAndVerify(activeWorkspace.workspaceId, buildApproved)}
                      className="inline-flex items-center gap-1.5 px-3.5 py-1.5 bg-accent text-white font-medium hover:opacity-90 disabled:opacity-40"
                    >
                      <Hammer className="h-3.5 w-3.5" />
                      {building ? "Compiling & Verifying..." : "Compile & Verify Clean-Room Build"}
                    </button>
                  </div>

                  {lastBuild && (
                    <div className="space-y-3">
                      <div className="p-3 bg-panel-primary border border-border-subtle space-y-1.5">
                        <div className="flex flex-wrap items-center gap-2">
                          <StatusPill variant={lastBuild.success ? "success" : "error"}>
                            {lastBuild.success ? "Build Succeeded" : "Build Failed"}
                          </StatusPill>
                          <StatusPill
                            variant={lastBuild.originalSha256VerifiedUnchanged ? "success" : "warning"}
                          >
                            {lastBuild.originalSha256VerifiedUnchanged
                              ? "Original SHA-256 Verified Untouched"
                              : "Original Hash Check Warning"}
                          </StatusPill>
                          <span className="font-mono text-[11px] text-fg-muted">
                            {lastBuild.compilerUsed} · {lastBuild.durationMs} ms
                          </span>
                        </div>
                        {lastBuild.outputBinaryPath && (
                          <div className="font-mono text-[11px] text-fg-secondary break-all">
                            Output Binary: <span className="text-fg-primary">{lastBuild.outputBinaryPath}</span>
                          </div>
                        )}
                      </div>

                      {lastBuild.equivalenceReport && (
                        <div className="p-3 bg-panel-primary border border-accent/40 space-y-2">
                          <div className="font-semibold text-fg-primary inline-flex items-center gap-1.5">
                            <CheckCircle2 className="h-3.5 w-3.5 text-status-success" />
                            Pure-Rust Equivalence Comparison vs Original (Read-Only)
                          </div>
                          <div className="grid grid-cols-2 md:grid-cols-4 gap-2 font-mono text-[11px]">
                            <div>
                              <span className="text-fg-muted">MinHash Jaccard: </span>
                              <span className="text-fg-primary">
                                {(lastBuild.equivalenceReport.minhashJaccardSimilarity * 100).toFixed(1)}%
                              </span>
                            </div>
                            <div>
                              <span className="text-fg-muted">Byte Cosine: </span>
                              <span className="text-fg-primary">
                                {(lastBuild.equivalenceReport.byteCosineSimilarity * 100).toFixed(1)}%
                              </span>
                            </div>
                            <div>
                              <span className="text-fg-muted">Export Overlap: </span>
                              <span className="text-fg-primary">
                                {lastBuild.equivalenceReport.exportJaccardSimilarity != null
                                  ? `${(lastBuild.equivalenceReport.exportJaccardSimilarity * 100).toFixed(1)}%`
                                  : "N/A"}
                              </span>
                            </div>
                            <div>
                              <span className="text-fg-muted">Entropy Δ: </span>
                              <span className="text-fg-primary">
                                {lastBuild.equivalenceReport.entropyDelta.toFixed(4)}
                              </span>
                            </div>
                          </div>
                          <div className="text-[11px] text-fg-secondary">
                            Verdict: {lastBuild.equivalenceReport.verdict}
                          </div>
                        </div>
                      )}

                      {(lastBuild.compilerStdout || lastBuild.compilerStderr) && (
                        <pre className="p-2.5 bg-app border border-border-subtle font-mono text-[11px] text-fg-muted whitespace-pre-wrap max-h-40 overflow-y-auto">
                          {lastBuild.compilerStdout}
                          {lastBuild.compilerStderr}
                        </pre>
                      )}
                    </div>
                  )}
                </div>
              )}
            </div>
          )}

          <div className="flex items-center gap-2 text-[11px] text-fg-muted pt-1">
            <ShieldCheck className="h-3.5 w-3.5 text-status-success shrink-0" />
            <span>
              Strictly authorized clean-room diagnostics &amp; engineering only. Zero host execution of target binaries, zero modification of original inputs, zero DRM/licensing bypass or credential extraction.
            </span>
          </div>
        </div>
      </div>
    </div>
  );
}
