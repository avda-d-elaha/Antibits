import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "@/app/App";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useProjectStore } from "@/stores/projectStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import { useAiStore } from "@/stores/aiStore";
import { useDependencyStore } from "@/stores/dependencyStore";
import { useCleanRoomStore } from "@/stores/cleanroomStore";
import { DEFAULT_SETTINGS } from "@/services/ipc";

describe("Antibits Phase 1 & Phase 2 Desktop Workspace", () => {
  beforeEach(() => {
    localStorage.clear();
    useWorkspaceStore.setState({
      activeActivity: "home",
      sidebarVisible: true,
      assistantVisible: true,
      bottomPanelVisible: true,
      splitViewEnabled: false,
      activeBottomTab: "logs",
      tabs: [{ id: "welcome", kind: "welcome", title: "Welcome", closable: true, dirty: false }],
      activeTabId: "welcome",
      secondaryTabId: null,
      pendingCloseTabId: null,
      commandPaletteOpen: false,
      aboutDialogOpen: false,
      devFixturesEnabled: false,
      simulatedErrorBanner: null,
      inspectedPaths: [],
      activeInspectedPath: null,
      importError: null,
    });
    useSettingsStore.setState({
      settings: structuredClone(DEFAULT_SETTINGS),
      draft: structuredClone(DEFAULT_SETTINGS),
      loaded: true,
      saving: false,
      dirty: false,
      error: null,
    });
    useDiscoveryStore.setState({
      onboarding: {
        completed: true,
        setupMode: "recommended",
        selectedComponentIds: [],
        completedAt: null,
        hasCachedDiscovery: false,
      },
      wizardOpen: false,
      wizardStep: 1,
      bundle: {
        systemProfile: null,
        tools: [],
        capabilities: [],
        verification: null,
        capturedAt: null,
      },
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
    });
    useProjectStore.setState({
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
    });
    useEngineStore.setState({
      health: null,
      capabilities: [],
      capturedAt: null,
      checkingHealth: false,
      error: null,
      presets: [],
      selectedMode: "recommended",
      customOperationIds: ["rea_controller_validate_path", "rea_classify", "rea_discover"],
      selectedPresetId: "builtin-pe-readonly-triage",
      selectedTargetPath: "",
      selectedTargetKind: null,
      attachToProject: true,
      plan: null,
      buildingPlan: false,
      running: false,
      liveEvents: [],
      latestRun: null,
      runs: [],
      artifactsResponse: null,
      loadingArtifacts: false,
      selectedArtifactId: null,
      activeArtifactContent: null,
      loadingArtifactContent: false,
      artifactSourceFilter: "all",
      artifactSearch: "",
    });
    useJobStore.setState({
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
    });
    useAiStore.setState({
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
    });
    useDependencyStore.setState({
      catalog: [],
      mode: "recommended",
      selectedToolIds: [],
      planPreview: null,
      planning: false,
      executing: false,
      progress: null,
      activeRun: null,
      runs: [],
      repairingToolId: null,
      repairResult: null,
      fixingToolId: null,
      fixingAll: false,
      fixResult: null,
      batchFixResult: null,
      error: null,
    });
    useCleanRoomStore.setState({
      scanningRegistry: false,
      activeRegistrySnapshot: null,
      registrySnapshots: [],
      registryDiff: null,
      preparingTrace: false,
      launchingTrace: false,
      parsingTrace: false,
      traceSessions: [],
      activeTraceSessionId: null,
      traceDiff: null,
      scaffolding: false,
      building: false,
      workspaces: [],
      activeWorkspaceId: null,
      lastBuild: null,
      error: null,
    });
  });

  it("renders the IDE shell with temporary text wordmark, Home dropzone, and honest offline engine status", async () => {
    render(<App />);

    expect(screen.getAllByText("Antibits").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("Drop a file or folder to begin")).toBeInTheDocument();
    expect(screen.getByText(/Engine: Offline/i)).toBeInTheDocument();
  });

  it("validates import paths and surfaces structured error recovery for invalid inputs", async () => {
    const user = userEvent.setup();
    render(<App />);

    const input = screen.getByLabelText("Validate Local Path (Read-Only)");
    await user.clear(input);
    await user.type(input, "D:\\Workspaces\\..\\secret.dll");
    expect(input).toHaveValue("D:\\Workspaces\\..\\secret.dll");
    await user.click(screen.getByRole("button", { name: /Inspect Path/i }));

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(/PATH_TRAVERSAL_REJECTED/i);
    });
  });

  it("opens Settings, tracks unsaved changes, and warns before closing dirty tab", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: "Settings" }));
    expect(screen.getByRole("heading", { name: "Settings" })).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Appearance" }));
    await user.click(screen.getByRole("button", { name: "Accent Emerald" }));

    expect(screen.getByText("Unsaved Changes")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Close Settings" }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByText(/Unsaved changes in Settings/i)).toBeInTheDocument();
  });

  it("opens Command Palette with Ctrl+K and toggles Split View", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.keyboard("{Control>}k{/Control}");
    expect(screen.getByRole("dialog", { name: "Command Palette" })).toBeInTheDocument();

    const search = screen.getByPlaceholderText(/Type a command or view name/i);
    await user.type(search, "Split Editor");
    await user.keyboard("{Enter}");

    expect(useWorkspaceStore.getState().splitViewEnabled).toBe(true);
    expect(screen.getByRole("tablist", { name: "Secondary Split Tabs" })).toBeInTheDocument();
  });

  it("runs Tool Discovery in Tool Manager, strictly separates Installed/Working/Integrated, and shows Capability Map + Diagnostic Report", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: "Tool Manager" }));
    await user.click(screen.getByRole("button", { name: /Run Live Tool Discovery/i }));

    await waitFor(() => {
      expect(screen.getByText("1. Installed")).toBeInTheDocument();
    });
    expect(screen.getByText("2. Working")).toBeInTheDocument();
    expect(screen.getByText("3. Integrated")).toBeInTheDocument();
    expect(screen.getAllByText("REA Autopilot Engine V2").length).toBeGreaterThanOrEqual(1);

    // Open Diagnostic Report modal
    await user.click(screen.getByRole("button", { name: /Diagnostic Report/i }));
    await waitFor(() => {
      expect(screen.getByRole("dialog", { name: "Tool Diagnostic Report" })).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: "Close diagnostic report" }));

    // Switch to Capability Map subview
    await user.click(screen.getByRole("button", { name: /Capability Map/i }));
    expect(screen.getByText("Gated Static Binary Analysis (REA + Ghidra)")).toBeInTheDocument();
  });

  it("walks through all 5 steps of the First-Launch Onboarding Wizard including Recommended, Custom, and Use Existing modes", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Reopen First-Launch Wizard via Command Palette
    await user.keyboard("{Control>}k{/Control}");
    const search = screen.getByPlaceholderText(/Type a command or view name/i);
    await user.type(search, "First-Launch Setup Wizard");
    await user.keyboard("{Enter}");

    // Step 1: Welcome
    expect(screen.getByRole("dialog", { name: "Antibits First-Launch Setup Wizard" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Get Started/i }));

    // Step 2: System Detection
    await waitFor(() => {
      expect(screen.getByText("Step 2 — System Detection")).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(screen.getByText("REA Detected")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: /Discover Tools/i }));

    // Step 3: Tool Discovery
    await waitFor(() => {
      expect(screen.getByText("Step 3 — Tool Discovery")).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(screen.getByText("REA Autopilot Engine V2")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: /Continue to Setup Options/i }));

    // Step 4: Setup Options (Recommended, Custom, Use Existing)
    await waitFor(() => {
      expect(screen.getByText("Step 4 — Setup Options")).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: /B\. Custom Setup/i }));
    await user.click(screen.getByRole("button", { name: /C\. Use Existing Setup/i }));
    await user.click(screen.getByRole("button", { name: /A\. Recommended Setup/i }));
    await user.click(screen.getByRole("button", { name: /Verify Environment/i }));

    // Step 5: Verification -> Enter Workspace
    expect(screen.getByText("Step 5 — Environment Verification")).toBeInTheDocument();
    expect(screen.getByText(/Ready for Workspace/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Enter Antibits Workspace/i }));

    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: "Antibits First-Launch Setup Wizard" })
      ).not.toBeInTheDocument();
    });
  });

  it("creates an .antibits project with a validated DLL input, persists it to Recent Projects, renames it, and explores directories safely", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open New Project dialog from Home
    await user.click(screen.getByRole("button", { name: "New Project" }));
    expect(screen.getByRole("dialog", { name: "New Antibits Project" })).toBeInTheDocument();

    const nameInput = screen.getByLabelText("Project Name");
    await user.clear(nameInput);
    await user.type(nameInput, "SampleDll Audit");
    expect(nameInput).toHaveValue("SampleDll Audit");
    const pathInput = screen.getByLabelText("Initial File or Folder (Optional, Read-Only)");
    await user.clear(pathInput);
    await user.type(pathInput, "D:\\REA-Sandbox\\Input\\original.dll");
    expect(pathInput).toHaveValue("D:\\REA-Sandbox\\Input\\original.dll");
    await user.click(screen.getByRole("button", { name: "Create Project" }));

    await waitFor(() => {
      expect(useProjectStore.getState().error).toBeNull();
      expect(useProjectStore.getState().activeProject).not.toBeNull();
    });
    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "SampleDll Audit" })).toBeInTheDocument();
    });
    expect(screen.getByText("Schema v1")).toBeInTheDocument();
    expect(screen.getAllByText("original.dll").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByText("Verified OK")).toBeInTheDocument();

    // Rename project cleanly
    await user.click(screen.getByRole("button", { name: "Rename" }));
    const renameInput = screen.getByLabelText("New Project Name");
    await user.clear(renameInput);
    await user.type(renameInput, "SampleDll Audit Renamed");
    await user.click(screen.getByRole("button", { name: "Save Name" }));

    await waitFor(() => {
      expect(screen.getByRole("heading", { name: "SampleDll Audit Renamed" })).toBeInTheDocument();
    });

    // Verify recent projects persisted and visible across TopBar, Explorer, Assistant, and Home Recent Projects
    await user.click(screen.getByRole("tab", { name: "Welcome" }));
    await waitFor(() => {
      expect(screen.getAllByText("SampleDll Audit Renamed").length).toBeGreaterThanOrEqual(3);
    });
  });

  it("checks live read-only REA engine health, plans Recommended/Custom/Preset workflows, saves custom preset, and runs read-only inspection", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open Operations activity -> opens Execution Plan
    await user.click(screen.getByRole("button", { name: "Operations" }));
    expect(screen.getByRole("heading", { name: /Engine Operations & Execution Plan/i })).toBeInTheDocument();

    // Initially offline -> execute button disabled
    expect(screen.getByRole("button", { name: /Run Read-Only Operations/i })).toBeDisabled();

    // Check Engine Health
    await user.click(screen.getByRole("button", { name: /Check Engine Health/i }));
    await waitFor(() => {
      expect(screen.getByText("Connected (Read-Only)")).toBeInTheDocument();
    });
    expect(screen.getByText(/Engine: Connected \(Read-Only\)/i)).toBeInTheDocument();

    // Specify manual Windows target path
    const targetInput = screen.getByLabelText(/Or Specify Local Windows Target Path/i);
    await user.clear(targetInput);
    await user.type(targetInput, "D:\\REA-Sandbox\\Input\\original.dll");
    await user.click(screen.getByRole("button", { name: "Use Path" }));

    await waitFor(() => {
      expect(screen.getByText("/mnt/d/REA-Sandbox/Input/original.dll")).toBeInTheDocument();
    });

    // Switch to Custom mode -> verify gated Phase 5 operations are honestly disabled, and save a custom preset
    await user.click(screen.getByRole("button", { name: "custom" }));
    expect(screen.getByText(/Gated Two-Tier Static Analysis \(Ghidra\)/i)).toBeInTheDocument();
    expect(screen.getByText("Phase 5 Gated")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Save Preset/i }));
    const presetNameInput = screen.getByLabelText("New Preset Name");
    await user.clear(presetNameInput);
    await user.type(presetNameInput, "Fast DLL Check");
    expect(presetNameInput).toHaveValue("Fast DLL Check");
    await user.click(screen.getByRole("button", { name: "Confirm Save Preset" }));

    await waitFor(() => {
      expect(screen.getAllByText(/Fast DLL Check/i).length).toBeGreaterThanOrEqual(1);
    });

    // Execute read-only workflow and verify live results appear
    const runBtn = screen.getByRole("button", { name: /Run Read-Only Operations/i });
    expect(runBtn).toBeEnabled();
    await user.click(runBtn);

    await waitFor(() => {
      expect(screen.getByText(/Run Results — RUN-/i)).toBeInTheDocument();
    });
    expect(screen.getByText(/native_dll \(x86_64\)/i)).toBeInTheDocument();
  });

  it("loads existing REA artifacts and persisted run reports in read-only offline-capable Reports viewer", async () => {
    const user = userEvent.setup();
    render(<App />);

    await user.click(screen.getByRole("button", { name: "Reports" }));
    expect(
      screen.getByRole("heading", { name: /Existing REA Artifacts & Reports/i })
    ).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getAllByText("job_1_functional_report_verified.json").length).toBeGreaterThanOrEqual(1);
    });
    await waitFor(() => {
      expect(screen.getByText(/treated strictly as untrusted data/i)).toBeInTheDocument();
    });
    expect(screen.getByText(/Offline-Capable Local/i)).toBeInTheDocument();
  });

  it("submits a validated pipeline job with approval gate, honestly disables Pause, approves and executes stages, and inspects structured logs & REA checkpoints", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Connect engine & select target in Execution Plan
    await user.click(screen.getByRole("button", { name: "Operations" }));
    await user.click(screen.getByRole("button", { name: /Check Engine Health/i }));
    await waitFor(() => {
      expect(screen.getByText("Connected (Read-Only)")).toBeInTheDocument();
    });

    const targetInput = screen.getByLabelText(/Or Specify Local Windows Target Path/i);
    await user.clear(targetInput);
    await user.type(targetInput, "D:\\REA-Sandbox\\Input\\original.dll");
    await user.click(screen.getByRole("button", { name: "Use Path" }));

    // Submit to Phase 5 Job Pipeline (requireExecutionApproval=true by default)
    const submitBtn = screen.getByRole("button", { name: /Submit to Job Pipeline/i });
    await waitFor(() => expect(submitBtn).toBeEnabled());
    await user.click(submitBtn);

    await waitFor(() => {
      expect(
        screen.getByRole("heading", { name: /Visual Execution Pipeline & Job Management/i })
      ).toBeInTheDocument();
    });
    expect(screen.getAllByText("Waiting for approval").length).toBeGreaterThanOrEqual(1);
    expect(screen.getByRole("button", { name: /Pause/i })).toBeDisabled();

    // Approve & Start -> completes all 4 stages
    await user.click(screen.getByRole("button", { name: /Approve & Start/i }));
    await waitFor(() => {
      expect(screen.getAllByText("Completed").length).toBeGreaterThanOrEqual(1);
    });
    expect(screen.getByText(/4 \/ 4 stages/i)).toBeInTheDocument();

    // Inspect Structured Logs tab
    await user.click(screen.getByRole("tab", { name: /Structured Logs/i }));
    await waitFor(() => {
      expect(screen.getByText(/Explicit approval recorded/i)).toBeInTheDocument();
    });

    // Inspect Checkpoints tab (Antibits + verified REA job_state.json workspace)
    await user.click(screen.getByRole("tab", { name: /Checkpoints/i }));
    await waitFor(() => {
      expect(screen.getByText("job_textstats_01")).toBeInTheDocument();
    });
    expect(screen.getByText(/Verified via rea_autopilot\.py status/i)).toBeInTheDocument();
  });

  it("displays safe close confirmation dialog instead of silently abandoning active running jobs", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Wait for initial mount loadJobs() to settle before seeding active running job
    await waitFor(() => {
      expect(useJobStore.getState().loadingJobs).toBe(false);
    });

    // Seed an active running job in store
    const now = new Date().toISOString();
    useJobStore.setState({
      jobs: [
        {
          jobId: "JOB-ACTIVE01",
          correlationId: "AB-JOB-ACT01",
          dedupKey: "none|sample.dll|rea_classify",
          title: "Active PE Inspection",
          projectId: null,
          projectName: null,
          manifestPath: null,
          targetPath: "D:\\REA-Sandbox\\Input\\original.dll",
          targetInputKind: "library_dll",
          mode: "recommended",
          presetName: null,
          status: "running",
          requiresApproval: false,
          approvedAt: now,
          startedAt: now,
          finishedAt: null,
          durationMs: 200,
          completedStages: 1,
          totalStages: 4,
          failureReason: null,
          recoveryHint: null,
          resumedFromCheckpointId: null,
          savedReportPath: null,
          attachToManifest: false,
          createdAt: now,
          updatedAt: now,
          stages: [],
          checkpoints: [],
          controls: {
            canStart: false,
            canApprove: false,
            canPause: false,
            pauseUnavailableReason: "Not supported",
            canResumeCheckpoint: false,
            resumeCheckpointId: null,
            canStop: true,
            canRetry: false,
            canOpenResults: false,
          },
        },
      ],
      selectedJobId: "JOB-ACTIVE01",
    });

    await user.click(screen.getByRole("button", { name: "Close window" }));
    expect(screen.getByRole("dialog", { name: "Active Jobs Confirmation" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Save Checkpoint & Close/i })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Cancel Job & Close/i })).toBeInTheDocument();

    // Keep Running dismisses cleanly
    await user.click(screen.getByRole("button", { name: "Keep Running" }));
    expect(
      screen.queryByRole("dialog", { name: "Active Jobs Confirmation" })
    ).not.toBeInTheDocument();
  });

  it("detects local Ollama runtime, chats locally with token telemetry, reviews validated action proposals, and explains active reports as untrusted data", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Local Ollama runtime auto-detects installed models
    await waitFor(() => {
      expect(screen.getByText(/Ollama 0\.40\.6/i)).toBeInTheDocument();
    });
    expect(screen.getByLabelText("Local Model")).toHaveValue("qwen2.5:3b");
    await waitFor(() => {
      expect(screen.getByText(/Ctx: 32K/i)).toBeInTheDocument();
    });

    // Send prompt requesting a read-only inspection plan -> generates validated pending proposal
    const promptBox = screen.getByLabelText("AI Assistant instructions");
    await user.clear(promptBox);
    await user.type(promptBox, "Propose a read-only DLL inspection plan");
    await user.click(screen.getByRole("button", { name: /^Send$/i }));

    await waitFor(() => {
      expect(screen.getByText("Proposed Action Review")).toBeInTheDocument();
    });
    expect(screen.getByText(/Run Read-Only PE Inspection Pipeline/i)).toBeInTheDocument();
    expect(screen.getAllByText(/148 in \/ 52 out/i).length).toBeGreaterThanOrEqual(1);

    // Decline proposal cleanly and verify status persists as declined
    await user.click(screen.getByRole("button", { name: /Decline/i }));
    await waitFor(() => {
      expect(screen.getByText("declined")).toBeInTheDocument();
    });

    // Open Reports and click Explain with AI -> attaches report as untrusted data
    await user.click(screen.getByRole("button", { name: "Reports" }));
    const explainBtn = await screen.findByRole("button", { name: /Explain with AI/i });
    await user.click(explainBtn);

    await waitFor(() => {
      expect(
        screen.getByText(/Reviewed 1 attached artifact\(s\) strictly as untrusted data/i)
      ).toBeInTheDocument();
    });
  });

  it("manages missing dependencies with explicit approval, elevation disclosure, partial-failure tracking, and non-destructive repair diagnostics", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open Tool Manager and run discovery so registry is populated
    await user.click(screen.getByRole("button", { name: "Tool Manager" }));
    const scanBtn = await screen.findByRole("button", { name: /^Rescan Environment$/i });
    await user.click(scanBtn);

    await waitFor(() => {
      expect(screen.getByText(/MinGW-w64 C\+\+ Cross-Compiler/i)).toBeInTheDocument();
    });

    // Click Repair Integration on the currently selected verified tool -> opens structured Repair modal
    await user.click(screen.getByRole("button", { name: /Repair Integration/i }));
    await waitFor(() => {
      expect(
        screen.getByRole("dialog", { name: /Tool Repair & Verification Report/i })
      ).toBeInTheDocument();
    });
    expect(screen.getByText(/Windows Authenticode Signature/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Done$/i }));

    // Select the missing optional tool (mingw-gxx) and click Install Missing Component
    await user.click(screen.getByText(/MinGW-w64 C\+\+ Cross-Compiler/i));
    const installBtn = await screen.findByRole("button", { name: /Install Missing Component/i });
    await user.click(installBtn);

    // Switches to Dependency Manager in Custom mode with official source preview
    await waitFor(() => {
      expect(screen.getByText(/Proposed Changes Review \(Explicit Approval Gate\)/i)).toBeInTheDocument();
    });
    expect(screen.getByText(/13\.2\.0-6ubuntu1\+26\.1/i)).toBeInTheDocument();

    // Approve & Execute -> surfaces honest elevation-required partial status with recovery command
    const approveBtn = screen.getByRole("button", { name: /Approve & Execute Plan/i });
    expect(approveBtn).toBeEnabled();
    await user.click(approveBtn);

    await waitFor(() => {
      expect(screen.getAllByText(/Elevation Required/i).length).toBeGreaterThanOrEqual(1);
    });
    expect(screen.getAllByText(/g\+\+-mingw-w64-x86-64/i).length).toBeGreaterThanOrEqual(1);
  });

  it("applies display scaling and reduced motion tokens, dismisses dialogs via Escape, and shows accurate engine status in About", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open Settings -> Appearance and verify interface scaling + reduced motion apply to DOM
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(screen.getByRole("button", { name: /^Appearance$/i }));

    const scaleSelect = screen.getByLabelText("Interface Scaling");
    await user.selectOptions(scaleSelect, "150");
    expect(document.documentElement.getAttribute("data-interface-scale")).toBe("150");
    expect(document.documentElement.style.getPropertyValue("--ui-scale")).toBe("1.5");

    const motionCheck = screen.getByLabelText("Reduced Motion");
    await user.click(motionCheck);
    expect(document.documentElement.getAttribute("data-reduced-motion")).toBe("true");

    // Discard settings changes so subsequent Escape/modal checks stay clean
    await user.click(screen.getByRole("button", { name: /Discard/i }));
    expect(document.documentElement.getAttribute("data-interface-scale")).toBe("100");
    expect(document.documentElement.getAttribute("data-reduced-motion")).toBe("false");

    // Open About dialog via Help menu -> verify live engine status (no stale Phase 1 shell label) & Escape closes
    await user.click(screen.getByRole("button", { name: /^Help$/i }));
    await user.click(screen.getByRole("menuitem", { name: /About Antibits/i }));
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.queryByText(/Disabled \(Phase 1 Shell\)/i)).not.toBeInTheDocument();

    await user.keyboard("{Escape}");
    await waitFor(() => {
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });
  });

  it("runs offline mathematical PE binary inspection (entropy, PE mitigations, MinHash diff, hex, and strings)", async () => {
    const user = userEvent.setup();
    render(<App />);

    const pathInput = screen.getByLabelText(/Validate Local Path/i);
    fireEvent.change(pathInput, { target: { value: "D:\\REA-Sandbox\\Input\\original.dll" } });
    await user.click(screen.getByRole("button", { name: /Inspect Path/i }));

    // Mathematical Binary Engine renders Shannon entropy, Chi-Square & entropy SVG curve
    await waitFor(() => {
      expect(screen.getByText(/Offline Mathematical & PE Binary Engine/i)).toBeInTheDocument();
    });
    await waitFor(() => {
      expect(screen.getByText("5.8421")).toBeInTheDocument();
    });
    expect(screen.getByRole("img", { name: /Sliding-window Shannon entropy graph/i })).toBeInTheDocument();

    // PE Structure tab shows mitigations & sections
    await user.click(screen.getByRole("tab", { name: /PE Structure/i }));
    expect(screen.getByText(/ASLR: ON/i)).toBeInTheDocument();
    expect(screen.getByText(/90 \/ 100/i)).toBeInTheDocument();
    expect(screen.getByText(".text")).toBeInTheDocument();

    // Structural Diff (MinHash) compares against a second path
    await user.click(screen.getByRole("tab", { name: /MinHash Diff/i }));
    const compareInput = screen.getByLabelText("Second binary path to compare");
    fireEvent.change(compareInput, { target: { value: "D:\\REA-Sandbox\\Input\\candidate.dll" } });
    await user.click(screen.getByRole("button", { name: /Compare Binaries/i }));
    await waitFor(() => {
      expect(screen.getByText(/87\.5%/i)).toBeInTheDocument();
    });

    // Bounded Hex Inspector renders MZ header
    await user.click(screen.getByRole("tab", { name: /^Hex$/i }));
    await waitFor(() => {
      expect(screen.getByText(/4D 5A 90 00/i)).toBeInTheDocument();
    });

    // Bounded Strings Extractor shows DOS stub string
    await user.click(screen.getByRole("tab", { name: /Strings/i }));
    await waitFor(() => {
      expect(screen.getByText(/This program cannot be run in DOS mode\./i)).toBeInTheDocument();
    });
  }, 15000);

  it("supports live cross-workspace search and cryptographic audit chain verification in Settings", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Populate discovered tools first so Search finds live tools
    await user.click(screen.getByRole("button", { name: "Tool Manager" }));
    const scanBtn = await screen.findByRole("button", { name: /^Rescan Environment$/i });
    await user.click(scanBtn);
    await waitFor(() => {
      expect(screen.getByText(/MinGW-w64 C\+\+ Cross-Compiler/i)).toBeInTheDocument();
    });

    // Open Search activity bar and search for "MinGW"
    await user.click(screen.getByRole("button", { name: "Search" }));
    const searchBox = screen.getByLabelText("Search workspace");
    fireEvent.change(searchBox, { target: { value: "MinGW" } });
    await waitFor(() => {
      expect(screen.getByText(/match(es)? across workspace/i)).toBeInTheDocument();
    });

    // Verify Cryptographic Audit Hash Chain & Support Diagnostics in Settings -> Privacy & Security
    await user.click(screen.getByRole("button", { name: "Settings" }));
    await user.click(screen.getByRole("button", { name: /Privacy & Security/i }));
    const verifyBtn = await screen.findByRole("button", { name: /Verify Audit Chain/i });
    await user.click(verifyBtn);
    await waitFor(() => {
      expect(screen.getByText(/All 3 audit chain entries mathematically verified/i)).toBeInTheDocument();
    });

    // Verify Retention Cleanup in Settings -> Workspace
    await user.click(screen.getByRole("button", { name: /^Workspace$/i }));
    await user.click(screen.getByRole("button", { name: /Run Temporary Storage Cleanup/i }));
    await waitFor(() => {
      expect(screen.getByText(/none exceeded the 30-day retention window/i)).toBeInTheDocument();
    });
  }, 15000);

  it("fixes unintegrated tools in one click and asks explicit user permission before downloading missing tools", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open Tool Manager and populate registry
    await user.click(screen.getByRole("button", { name: "Tool Manager" }));
    const scanBtn = await screen.findByRole("button", { name: /^Rescan Environment$/i });
    await user.click(scanBtn);

    // REA Autopilot Engine V2 starts as not_integrated in preview fixture -> click 1-click Fix Integration
    const fixIntBtn = await screen.findByRole("button", {
      name: /Fix Integration for REA Autopilot Engine V2/i,
    });
    await user.click(fixIntBtn);

    await waitFor(() => {
      expect(screen.getByRole("dialog", { name: "One-Click Fix Report" })).toBeInTheDocument();
    });
    expect(screen.getByText(/Fixed & Verified/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Done$/i }));

    // Missing optional tool mingw-gxx -> click Setup -> MUST open Permission Confirmation Dialog first
    const setupBtn = await screen.findByRole("button", {
      name: /Download and Setup MinGW-w64 C\+\+ Cross-Compiler/i,
    });
    await user.click(setupBtn);

    await waitFor(() => {
      expect(
        screen.getByRole("dialog", { name: "Download & Setup Permission Required" })
      ).toBeInTheDocument();
    });
    expect(screen.getAllByText(/g\+\+-mingw-w64-x86-64/i).length).toBeGreaterThanOrEqual(2);
    expect(screen.getByRole("button", { name: /Grant Permission & Install/i })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Cancel$/i }));
    await waitFor(() => {
      expect(
        screen.queryByRole("dialog", { name: "Download & Setup Permission Required" })
      ).not.toBeInTheDocument();
    });
  }, 15000);

  it("runs Clean-Room Workbench: registry footprint scan & diff, isolated sandbox trace & differential trace, Wall-1/Wall-2 scaffold, and approved build verification", async () => {
    const user = userEvent.setup();
    render(<App />);

    // Open Clean-Room Workbench via Activity Bar
    await user.click(screen.getByRole("button", { name: "Clean-Room Workbench" }));
    expect(
      screen.getByRole("heading", { name: /Clean-Room & Behavioral Trace Workbench/i })
    ).toBeInTheDocument();

    // 1. Capture two registry footprint snapshots & compare diff
    const scanRegBtn = screen.getByRole("button", { name: /Scan Installed Apps & Registry/i });
    await user.click(scanRegBtn);
    await waitFor(() => {
      expect(screen.getByText("Sample Authorized App")).toBeInTheDocument();
    });
    await user.click(scanRegBtn);
    const compareBtn = await screen.findByRole("button", { name: /Compare Snapshots/i });
    await user.click(compareBtn);
    await waitFor(() => {
      expect(screen.getByText(/Detected \+1 added app/i)).toBeInTheDocument();
    });

    // 2. Isolated Sandbox Trace & Differential Tracing
    await user.click(screen.getByRole("tab", { name: /2\. Sandbox Trace & Diff/i }));
    const traceTarget = screen.getByLabelText("Sandbox trace target binary path");
    fireEvent.change(traceTarget, { target: { value: "D:\\REA-Sandbox\\Input\\original.dll" } });
    await user.click(screen.getByRole("button", { name: /Prepare Isolated \.wsb Session/i }));
    await waitFor(() => {
      expect(screen.getByText(/Session TRC-0001/i)).toBeInTheDocument();
    });
    await user.click(screen.getByRole("button", { name: /Parse Trace Output/i }));
    await waitFor(() => {
      expect(screen.getByText(/C:\\Antibits-Input\\config\.ini/i)).toBeInTheDocument();
    });

    // 3. Wall-1 Spec & Wall-2 Isolated Clean-Room Scaffold
    await user.click(screen.getByRole("tab", { name: /3\. Two-Wall Spec & Scaffold/i }));
    const specTarget = screen.getByLabelText("Clean-room target binary path");
    fireEvent.change(specTarget, { target: { value: "D:\\REA-Sandbox\\Input\\original.dll" } });
    await user.click(screen.getByRole("button", { name: /Generate Spec & Clean-Room Scaffold/i }));
    await waitFor(() => {
      expect(screen.getByText(/Original Files Untouched/i)).toBeInTheDocument();
    });
    expect(screen.getAllByText(/CLEANROOM_SPEC\.md/i).length).toBeGreaterThanOrEqual(1);

    // 4. Controlled Build & Equivalence Verification (requires explicit checkbox approval)
    await user.click(screen.getByRole("button", { name: /Go to Build & Verify/i }));
    const buildBtn = screen.getByRole("button", { name: /Compile & Verify Clean-Room Build/i });
    expect(buildBtn).toBeDisabled();
    await user.click(screen.getByRole("checkbox"));
    expect(buildBtn).toBeEnabled();
    await user.click(buildBtn);
    await waitFor(() => {
      expect(screen.getByText(/Original SHA-256 Verified Untouched/i)).toBeInTheDocument();
    });
    expect(screen.getByText(/Pure-Rust Equivalence Comparison vs Original/i)).toBeInTheDocument();
  }, 15000);
});
