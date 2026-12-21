import { useMemo, useState } from "react";
import {
  Clock,
  Cpu,
  FileText,
  FolderOpen,
  Layers,
  Play,
  Search as SearchIcon,
  Shield,
  Sliders,
  Sparkles,
  Wrench,
} from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import { useProjectStore } from "@/stores/projectStore";
import { useAiStore } from "@/stores/aiStore";
import { ProjectExplorer } from "@/features/projects/ProjectExplorer";
import { StatusPill } from "@/components/common/StatusPill";
import type { SettingsCategory } from "@/types/workspace";
import type { ToolCategoryKey } from "@/types/discovery";

const OPERATION_CATEGORIES = [
  "Project Discovery",
  "File Information",
  "Dependency Inspection",
  "Static Analysis",
  "Software Documentation",
  "Isolated Behavioral Testing",
  "Build Verification",
  "Regression Testing",
  "Report Generation",
];

const TOOL_CATEGORIES: { id: ToolCategoryKey; label: string }[] = [
  { id: "core_infrastructure", label: "Core Infrastructure" },
  { id: "analysis", label: "Analysis" },
  { id: "development", label: "Development" },
  { id: "compilation", label: "Compilation" },
  { id: "diagnostics", label: "Diagnostics" },
  { id: "testing", label: "Testing" },
  { id: "virtualization", label: "Virtualization" },
  { id: "ai_models", label: "AI Models" },
  { id: "runtime_dependencies", label: "Runtime Dependencies" },
  { id: "utilities", label: "Utilities" },
];

const SETTINGS_CATEGORIES: { id: SettingsCategory; label: string }[] = [
  { id: "general", label: "General" },
  { id: "appearance", label: "Appearance" },
  { id: "engine", label: "Engine" },
  { id: "ai", label: "AI Runtime" },
  { id: "tools", label: "Tools" },
  { id: "workspace", label: "Workspace" },
  { id: "performance", label: "Performance" },
  { id: "privacy", label: "Privacy & Security" },
  { id: "about", label: "About" },
];

export function Sidebar() {
  const activeActivity = useWorkspaceStore((s) => s.activeActivity);
  const activeSettingsCategory = useWorkspaceStore((s) => s.activeSettingsCategory);
  const setActiveSettingsCategory = useWorkspaceStore((s) => s.setActiveSettingsCategory);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const devFixturesEnabled = useWorkspaceStore((s) => s.devFixturesEnabled);
  const toggleDevFixtures = useWorkspaceStore((s) => s.toggleDevFixtures);
  const inspectedPaths = useWorkspaceStore((s) => s.inspectedPaths);
  const inspectPath = useWorkspaceStore((s) => s.inspectPath);
  const selectedToolCat = useDiscoveryStore((s) => s.selectedCategory);
  const setSelectedToolCat = useDiscoveryStore((s) => s.setSelectedCategory);
  const discoveredTools = useDiscoveryStore((s) => s.bundle.tools);
  const engineHealth = useEngineStore((s) => s.health);
  const engineCaps = useEngineStore((s) => s.capabilities);
  const checkingHealth = useEngineStore((s) => s.checkingHealth);
  const checkEngineHealth = useEngineStore((s) => s.checkHealth);
  const engineRuns = useEngineStore((s) => s.runs);
  const artifactsResp = useEngineStore((s) => s.artifactsResponse);
  const openArtifact = useEngineStore((s) => s.openArtifact);
  const engineConnected = engineHealth?.status.state === "connected_read_only";
  const pipelineJobs = useJobStore((s) => s.jobs);
  const selectJob = useJobStore((s) => s.selectJob);
  const activeProject = useProjectStore((s) => s.activeProject);
  const selectProjectInput = useProjectStore((s) => s.setSelectedInputId);
  const aiConversations = useAiStore((s) => s.conversations);
  const openAiConversation = useAiStore((s) => s.openConversation);
  const setSelectedToolId = useDiscoveryStore((s) => s.setSelectedToolId);

  const [searchInput, setSearchInput] = useState("");

  const searchResults = useMemo(() => {
    const q = searchInput.trim().toLowerCase();
    if (!q) return null;

    const inputs = (activeProject?.manifest.inputs ?? [])
      .filter(
        (inp) =>
          inp.fileName.toLowerCase().includes(q) ||
          inp.normalizedPath.toLowerCase().includes(q) ||
          inp.inputKind.toLowerCase().includes(q)
      )
      .slice(0, 8);

    const tools = discoveredTools
      .filter(
        (t) =>
          t.displayName.toLowerCase().includes(q) ||
          t.id.toLowerCase().includes(q) ||
          t.description.toLowerCase().includes(q)
      )
      .slice(0, 8);

    const artifacts = (artifactsResp?.artifacts ?? [])
      .filter(
        (a) =>
          a.title.toLowerCase().includes(q) ||
          a.displayPath.toLowerCase().includes(q) ||
          a.relativeGroup.toLowerCase().includes(q)
      )
      .slice(0, 8);

    const jobs = pipelineJobs
      .filter(
        (j) =>
          j.jobId.toLowerCase().includes(q) ||
          j.title.toLowerCase().includes(q) ||
          j.status.toLowerCase().includes(q)
      )
      .slice(0, 6);

    const conversations = aiConversations
      .filter(
        (c) =>
          c.title.toLowerCase().includes(q) ||
          (c.modelName ?? "").toLowerCase().includes(q)
      )
      .slice(0, 5);

    const total =
      inputs.length + tools.length + artifacts.length + jobs.length + conversations.length;
    return { inputs, tools, artifacts, jobs, conversations, total };
  }, [activeProject, aiConversations, artifactsResp, discoveredTools, pipelineJobs, searchInput]);

  const headerTitle: Record<string, string> = {
    home: "WORKSPACE HOME",
    explorer: "PROJECT EXPLORER",
    search: "SEARCH",
    operations: "OPERATIONS",
    cleanroom: "CLEAN-ROOM WORKBENCH",
    tools: "TOOL MANAGER",
    reports: "REPORTS",
    history: "PROJECT HISTORY",
    settings: "SETTINGS",
  };

  return (
    <aside
      aria-label="Left Sidebar"
      className="h-full bg-sidebar flex flex-col overflow-hidden select-none"
    >
      <div className="h-9 px-3 flex items-center justify-between border-b border-border-subtle shrink-0">
        <span className="text-[11px] font-semibold tracking-wider text-fg-secondary">
          {headerTitle[activeActivity] ?? "WORKSPACE"}
        </span>
        {devFixturesEnabled && <StatusPill variant="fixture">Fixture</StatusPill>}
      </div>

      <div className="flex-1 overflow-y-auto p-2 space-y-3 text-secondary">
        {activeActivity === "home" && (
          <>
            <div className="space-y-1">
              <div className="px-1.5 text-[11px] uppercase tracking-wider text-fg-muted">
                Quick Navigation
              </div>
              <button
                type="button"
                onClick={() => openTab("welcome")}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
              >
                <FolderOpen className="h-3.5 w-3.5 text-accent" />
                Welcome & Import
              </button>
              <button
                type="button"
                onClick={() => openTab("project-overview")}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
              >
                <Layers className="h-3.5 w-3.5 text-fg-muted" />
                Project Overview
              </button>
              <button
                type="button"
                onClick={() => openTab("tool-manager")}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
              >
                <Wrench className="h-3.5 w-3.5 text-fg-muted" />
                Manage Environment
              </button>
              <button
                type="button"
                onClick={() => openTab("execution-plan")}
                className="w-full flex items-center gap-2 px-2 py-1.5 text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
              >
                <Play className="h-3.5 w-3.5 text-fg-muted" />
                Execution Plan Preview
              </button>
            </div>

            <div className="space-y-1 pt-2 border-t border-border-subtle">
              <div className="px-1.5 text-[11px] uppercase tracking-wider text-fg-muted">
                Recently Inspected Paths
              </div>
              {inspectedPaths.length === 0 ? (
                <p className="px-2 py-1.5 text-fg-muted text-[12px]">
                  No paths inspected in this session.
                </p>
              ) : (
                inspectedPaths.map((p) => (
                  <button
                    key={p.normalizedPath}
                    type="button"
                    onClick={() => void inspectPath(p.normalizedPath)}
                    className="w-full text-left px-2 py-1.5 hover:bg-hover transition-colors duration-fast"
                  >
                    <div className="text-fg-primary truncate">{p.fileName}</div>
                    <div className="font-mono text-[10px] text-fg-muted truncate">
                      {p.normalizedPath}
                    </div>
                  </button>
                ))
              )}
            </div>

            {import.meta.env.DEV && (
              <div className="pt-2 border-t border-border-subtle px-1.5 space-y-2">
                <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                  Dev UI Fixtures
                </div>
                <button
                  type="button"
                  onClick={toggleDevFixtures}
                  className={`w-full px-2.5 py-1.5 text-left border text-[12px] transition-colors duration-fast ${
                    devFixturesEnabled
                      ? "border-status-warning/40 bg-status-warning/10 text-status-warning"
                      : "border-border-subtle bg-panel-primary text-fg-secondary hover:bg-hover hover:text-fg-primary"
                  }`}
                >
                  {devFixturesEnabled ? "Disable Dev Fixtures" : "Preview Dev Fixtures"}
                </button>
                <p className="text-[11px] text-fg-muted leading-snug">
                  Development-only fixture previews (stripped from production desktop builds).
                </p>
              </div>
            )}
          </>
        )}

        {activeActivity === "explorer" && <ProjectExplorer />}

        {activeActivity === "search" && (
          <div className="space-y-2.5">
            <div className="relative">
              <SearchIcon className="h-3.5 w-3.5 text-fg-muted absolute left-2.5 top-2.5" />
              <input
                type="text"
                aria-label="Search workspace"
                value={searchInput}
                onChange={(e) => setSearchInput(e.target.value)}
                placeholder="Search tools, inputs, reports, jobs..."
                className="w-full pl-8 pr-2.5 py-1.5 bg-panel-primary border border-border-subtle text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
              />
            </div>

            {!searchResults ? (
              <div className="p-2.5 border border-border-subtle bg-panel-primary text-[11px] text-fg-muted space-y-1.5">
                <div className="text-fg-secondary font-medium">Live Cross-Workspace Search</div>
                <p className="leading-snug">
                  Searches active project inputs ({activeProject?.manifest.inputs.length ?? 0}),
                  registered tools ({discoveredTools.length}), REA reports (
                  {artifactsResp?.artifacts.length ?? 0}), pipeline jobs ({pipelineJobs.length}),
                  and AI conversations ({aiConversations.length}).
                </p>
                <p className="text-[10px]">
                  Tip: press <kbd className="font-mono text-fg-primary">Ctrl+K</kbd> for commands.
                </p>
              </div>
            ) : searchResults.total === 0 ? (
              <div className="p-3 border border-border-subtle bg-panel-primary text-[11px] text-fg-muted text-center">
                No workspace matches for &ldquo;{searchInput.trim()}&rdquo;.
              </div>
            ) : (
              <div className="space-y-2.5">
                <div className="px-1 text-[10px] font-mono text-fg-muted">
                  {searchResults.total} match{searchResults.total === 1 ? "" : "es"} across workspace
                </div>

                {searchResults.inputs.length > 0 && (
                  <div className="space-y-0.5">
                    <div className="px-1 text-[10px] uppercase tracking-wider text-fg-muted">
                      Project Inputs ({searchResults.inputs.length})
                    </div>
                    {searchResults.inputs.map((inp) => (
                      <button
                        key={inp.id}
                        type="button"
                        onClick={() => {
                          selectProjectInput(inp.id);
                          openTab("file-info", { title: `Inspect: ${inp.fileName}` });
                        }}
                        className="w-full text-left px-2 py-1 bg-panel-primary border border-border-subtle hover:bg-hover"
                      >
                        <div className="text-[11px] text-fg-primary truncate">{inp.fileName}</div>
                        <div className="font-mono text-[10px] text-fg-muted truncate">
                          {inp.inputKind} · {inp.normalizedPath}
                        </div>
                      </button>
                    ))}
                  </div>
                )}

                {searchResults.tools.length > 0 && (
                  <div className="space-y-0.5">
                    <div className="px-1 text-[10px] uppercase tracking-wider text-fg-muted">
                      Tools ({searchResults.tools.length})
                    </div>
                    {searchResults.tools.map((t) => (
                      <button
                        key={t.id}
                        type="button"
                        onClick={() => {
                          setSelectedToolCat("all");
                          setSelectedToolId(t.id);
                          openTab("tool-manager");
                        }}
                        className="w-full flex items-center justify-between gap-1 text-left px-2 py-1 bg-panel-primary border border-border-subtle hover:bg-hover"
                      >
                        <span className="text-[11px] text-fg-primary truncate min-w-0 flex-1">
                          {t.displayName}
                        </span>
                        <span
                          className="font-mono text-[10px] text-fg-muted shrink-0 max-w-[78px] truncate"
                          title={t.currentVersion ?? "missing"}
                        >
                          {t.installed === "installed" ? t.currentVersion ?? "installed" : "missing"}
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                {searchResults.artifacts.length > 0 && (
                  <div className="space-y-0.5">
                    <div className="px-1 text-[10px] uppercase tracking-wider text-fg-muted">
                      Reports &amp; Artifacts ({searchResults.artifacts.length})
                    </div>
                    {searchResults.artifacts.map((a) => (
                      <button
                        key={a.id}
                        type="button"
                        onClick={() => {
                          openTab("reports");
                          void openArtifact(a.id);
                        }}
                        className="w-full text-left px-2 py-1 bg-panel-primary border border-border-subtle hover:bg-hover"
                      >
                        <div className="text-[11px] text-fg-primary truncate">{a.title}</div>
                        <div className="font-mono text-[10px] text-fg-muted truncate">
                          {a.relativeGroup}
                        </div>
                      </button>
                    ))}
                  </div>
                )}

                {searchResults.jobs.length > 0 && (
                  <div className="space-y-0.5">
                    <div className="px-1 text-[10px] uppercase tracking-wider text-fg-muted">
                      Pipeline Jobs ({searchResults.jobs.length})
                    </div>
                    {searchResults.jobs.map((j) => (
                      <button
                        key={j.jobId}
                        type="button"
                        onClick={() => {
                          selectJob(j.jobId);
                          openTab("operation-progress");
                        }}
                        className="w-full flex items-center justify-between gap-1 text-left px-2 py-1 bg-panel-primary border border-border-subtle hover:bg-hover"
                      >
                        <span className="text-[11px] text-fg-primary truncate">{j.title}</span>
                        <span className="font-mono text-[10px] text-fg-muted shrink-0">
                          {j.status}
                        </span>
                      </button>
                    ))}
                  </div>
                )}

                {searchResults.conversations.length > 0 && (
                  <div className="space-y-0.5">
                    <div className="px-1 text-[10px] uppercase tracking-wider text-fg-muted">
                      AI Sessions ({searchResults.conversations.length})
                    </div>
                    {searchResults.conversations.map((c) => (
                      <button
                        key={c.conversationId}
                        type="button"
                        onClick={() => {
                          if (!useWorkspaceStore.getState().assistantVisible) {
                            useWorkspaceStore.getState().toggleAssistant();
                          }
                          void openAiConversation(c.conversationId);
                        }}
                        className="w-full flex items-center gap-1.5 text-left px-2 py-1 bg-panel-primary border border-border-subtle hover:bg-hover"
                      >
                        <Sparkles className="h-3 w-3 text-accent shrink-0" />
                        <span className="text-[11px] text-fg-primary truncate">{c.title}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {activeActivity === "operations" && (
          <div className="space-y-2">
            <div className="p-2 border border-border-subtle bg-panel-primary space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-fg-primary font-medium">Engine Bridge</span>
                <StatusPill variant={engineConnected ? "success" : "warning"}>
                  {engineConnected ? "Read-Only" : "Offline"}
                </StatusPill>
              </div>
              <p className="text-[11px] text-fg-muted leading-snug">
                {engineConnected
                  ? `${engineCaps.filter((c) => c.supportedInPhase4).length} read-only capabilities ready via WSL2.`
                  : "Verify WSL2 REA connectivity to run read-only workflows."}
              </p>
              <button
                type="button"
                disabled={checkingHealth}
                onClick={() => void checkEngineHealth()}
                className="w-full px-2 py-1 border border-border-subtle bg-panel-secondary text-[11px] text-fg-primary hover:bg-hover disabled:opacity-50"
              >
                {checkingHealth ? "Checking..." : engineConnected ? "Refresh Health" : "Check Health"}
              </button>
            </div>

            <div className="space-y-0.5">
              {OPERATION_CATEGORIES.map((op) => {
                const matching = engineCaps.filter((c) => c.category === op);
                const runnable = matching.filter((c) => c.supportedInPhase4).length;
                return (
                  <button
                    key={op}
                    type="button"
                    onClick={() => openTab("execution-plan")}
                    className="w-full flex items-center justify-between px-2 py-1.5 text-left text-fg-secondary hover:bg-hover hover:text-fg-primary transition-colors duration-fast"
                  >
                    <span className="truncate">{op}</span>
                    <span
                      className={`font-mono text-[10px] shrink-0 ${
                        runnable > 0 ? "text-status-info" : "text-fg-muted"
                      }`}
                    >
                      {runnable > 0 ? `${runnable} RO` : "Phase 5"}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {activeActivity === "tools" && (
          <div className="space-y-1">
            <div className="px-1.5 text-[11px] uppercase tracking-wider text-fg-muted">
              Registry Categories
            </div>
            <button
              type="button"
              onClick={() => {
                setSelectedToolCat("all");
                openTab("tool-manager");
              }}
              className={`w-full flex items-center justify-between px-2 py-1.5 text-left transition-colors duration-fast ${
                selectedToolCat === "all"
                  ? "bg-accent-muted text-fg-primary"
                  : "text-fg-secondary hover:bg-hover hover:text-fg-primary"
              }`}
            >
              <span>All Components</span>
              <span className="font-mono text-[10px] text-fg-muted">{discoveredTools.length}</span>
            </button>
            {TOOL_CATEGORIES.map((cat) => {
              const count = discoveredTools.filter((t) => t.category === cat.id).length;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => {
                    setSelectedToolCat(cat.id);
                    openTab("tool-manager");
                  }}
                  className={`w-full flex items-center justify-between px-2 py-1.5 text-left transition-colors duration-fast ${
                    selectedToolCat === cat.id
                      ? "bg-accent-muted text-fg-primary"
                      : "text-fg-secondary hover:bg-hover hover:text-fg-primary"
                  }`}
                >
                  <span className="truncate">{cat.label}</span>
                  <span className="font-mono text-[10px] text-fg-muted shrink-0">
                    {discoveredTools.length > 0 ? count : "—"}
                  </span>
                </button>
              );
            })}
          </div>
        )}

        {activeActivity === "reports" && (
          <div className="space-y-2">
            <button
              type="button"
              onClick={() => openTab("reports")}
              className="w-full flex items-center justify-between gap-2 px-2 py-1.5 text-fg-primary bg-panel-primary border border-border-subtle hover:bg-hover"
            >
              <span className="inline-flex items-center gap-2">
                <FileText className="h-3.5 w-3.5 text-accent" />
                Open Reports Workspace
              </span>
              {artifactsResp && (
                <span className="font-mono text-[10px] text-fg-muted">
                  {artifactsResp.artifacts.length}
                </span>
              )}
            </button>
            <p className="px-1.5 text-[11px] text-fg-muted">
              Existing REA artifacts, Windows sandbox reports, and Antibits runs remain browsable
              read-only (local reports work offline).
            </p>
            {artifactsResp && artifactsResp.artifacts.length > 0 && (
              <div className="space-y-0.5 pt-1 border-t border-border-subtle">
                {artifactsResp.artifacts.slice(0, 8).map((a) => (
                  <button
                    key={a.id}
                    type="button"
                    onClick={() => {
                      openTab("reports");
                      void openArtifact(a.id);
                    }}
                    className="w-full text-left px-2 py-1 text-[11px] text-fg-secondary hover:bg-hover hover:text-fg-primary truncate"
                  >
                    {a.title}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {activeActivity === "history" && (
          <div className="space-y-2">
            <button
              type="button"
              onClick={() => openTab("operation-progress")}
              className="w-full flex items-center justify-between gap-2 px-2 py-1.5 text-fg-primary bg-panel-primary border border-border-subtle hover:bg-hover"
            >
              <span className="inline-flex items-center gap-2">
                <Clock className="h-3.5 w-3.5 text-accent" />
                Pipeline Jobs &amp; Checkpoints
              </span>
              <span className="font-mono text-[10px] text-fg-muted">{pipelineJobs.length}</span>
            </button>
            {pipelineJobs.length === 0 && engineRuns.length === 0 ? (
              <p className="px-1.5 text-[11px] text-fg-muted">
                No jobs recorded yet. Submit a plan to track stages, structured logs, and
                checkpoints.
              </p>
            ) : (
              <div className="space-y-1">
                {pipelineJobs.slice(0, 8).map((job) => (
                  <button
                    key={job.jobId}
                    type="button"
                    onClick={() => {
                      selectJob(job.jobId);
                      openTab("operation-progress");
                    }}
                    className="w-full text-left p-2 bg-panel-primary border border-border-subtle hover:bg-hover space-y-0.5"
                  >
                    <div className="flex items-center justify-between gap-1">
                      <span className="font-mono text-[11px] text-fg-primary">{job.jobId}</span>
                      <span className="font-mono text-[10px] text-fg-muted">{job.status}</span>
                    </div>
                    <div className="text-[11px] text-fg-muted truncate">
                      {job.title} ({job.completedStages}/{job.totalStages})
                    </div>
                  </button>
                ))}
                {engineRuns.slice(0, 4).map((run) => (
                  <button
                    key={run.runId}
                    type="button"
                    onClick={() => {
                      openTab("reports");
                      void openArtifact(`run::${run.runId}`);
                    }}
                    className="w-full text-left p-2 bg-panel-primary border border-border-subtle hover:bg-hover space-y-0.5"
                  >
                    <div className="flex items-center justify-between gap-1">
                      <span className="font-mono text-[11px] text-fg-primary">{run.runId}</span>
                      <span className="font-mono text-[10px] text-fg-muted">{run.status}</span>
                    </div>
                    <div className="text-[11px] text-fg-muted truncate">{run.summary}</div>
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        {activeActivity === "cleanroom" && (
          <div className="space-y-3">
            <div className="p-2.5 bg-panel-primary border border-border-subtle space-y-1.5">
              <div className="text-[11px] uppercase tracking-wider text-fg-muted">
                Two-Wall Clean-Room Pipeline
              </div>
              <p className="text-[11px] text-fg-secondary leading-relaxed">
                1. Registry Footprint &amp; Diff
                <br />
                2. Isolated Sandbox Trace &amp; Diff
                <br />
                3. Wall-1 Spec &amp; Wall-2 Scaffold
                <br />
                4. Approved Build &amp; Equivalence Check
              </p>
              <button
                type="button"
                onClick={() => openTab("cleanroom")}
                className="w-full py-1 px-2 bg-accent text-white text-[11px] font-medium hover:opacity-90"
              >
                Open Clean-Room Workbench
              </button>
            </div>
            <div className="p-2 bg-panel-primary border border-border-subtle text-[11px] text-fg-muted">
              Original inputs stay strictly read-only. Target binaries never execute on your host OS.
            </div>
          </div>
        )}

        {activeActivity === "settings" && (
          <div className="space-y-0.5">
            {SETTINGS_CATEGORIES.map((cat) => {
              const active = activeSettingsCategory === cat.id;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setActiveSettingsCategory(cat.id)}
                  className={`w-full flex items-center gap-2 px-2.5 py-1.5 text-left transition-colors duration-fast ${
                    active
                      ? "bg-accent-muted text-fg-primary border-l-2 border-accent"
                      : "text-fg-secondary hover:bg-hover hover:text-fg-primary"
                  }`}
                >
                  {cat.id === "privacy" ? (
                    <Shield className="h-3.5 w-3.5 shrink-0" />
                  ) : cat.id === "performance" ? (
                    <Cpu className="h-3.5 w-3.5 shrink-0" />
                  ) : (
                    <Sliders className="h-3.5 w-3.5 shrink-0" />
                  )}
                  <span>{cat.label}</span>
                </button>
              );
            })}
          </div>
        )}
      </div>
    </aside>
  );
}
