import type { PipelineStageFixture, ToolRegistryItem } from "@/types/workspace";

/**
 * PHASE 1 DEVELOPMENT FIXTURES ONLY.
 * Never presented as live environment telemetry or live engine execution results.
 * Every consumer must visually display the [DEV FIXTURE] badge when rendered.
 */

export const FIXTURE_PROJECT = {
  id: "fixture-sample-dll-01",
  name: "sample_textstats_fixture",
  manifestFile: "sample_textstats_fixture.antibits",
  inputPath: "C:\\Workspace\\Fixtures\\textstats_app\\textstats.exe",
  inputType: "Windows PE32+ Application Directory",
  environment: "Windows 11 x64 + WSL2 Ubuntu",
  schemaVersion: "1.0.0",
  lastOpened: "2026-12-20 05:45 UTC",
  isFixture: true as const,
};

export const FIXTURE_EXPLORER_SECTIONS = [
  {
    id: "imported",
    label: "Imported Inputs (Read-Only)",
    items: [
      { id: "f-exe", name: "textstats.exe", meta: "PE32+ · 88.1 KB", tab: "file-info" as const },
      { id: "f-dll", name: "strhelper.dll", meta: "DLL · 42.4 KB", tab: "file-info" as const },
    ],
  },
  {
    id: "artifacts",
    label: "Project Artifacts",
    items: [
      { id: "f-inv", name: "inventory.manifest.json", meta: "JSON · Fixture", tab: "code-viewer" as const },
      { id: "f-spec", name: "functional_spec.md", meta: "Markdown · Fixture", tab: "reports" as const },
    ],
  },
  {
    id: "reports",
    label: "Saved Reports",
    items: [
      { id: "f-rep", name: "static_inspection_summary.json", meta: "Verified Schema", tab: "reports" as const },
    ],
  },
  {
    id: "checkpoints",
    label: "Saved Checkpoints",
    items: [
      { id: "f-chk", name: "chk_001_discovery_complete", meta: "Resumable", tab: "operation-progress" as const },
    ],
  },
];

export const FIXTURE_TOOLS: ToolRegistryItem[] = [
  {
    id: "rea-autopilot-engine",
    displayName: "REA Autopilot Engine V2",
    category: "Core Infrastructure",
    description: "Independent CLI-driven analysis, planning, and verification engine in WSL2.",
    version: "V2 (Phase 0 Reference)",
    supportedRange: ">= 2.0",
    environment: "WSL2 Ubuntu",
    installPath: "/home/<user>/rea-test/autopilot/engine/rea_autopilot.py",
    source: "Existing Local Installation",
    installed: "Installed",
    working: "Unverified",
    integrated: "Not Integrated",
    estimatedStorage: "Existing (0 MB)",
    isFixture: true,
  },
  {
    id: "rea-controller",
    displayName: "REA Control Plane",
    category: "Core Infrastructure",
    description: "Read-only controller and hash-bound authorization gate.",
    version: "V4",
    supportedRange: ">= 4.0",
    environment: "WSL2 Ubuntu",
    installPath: "/opt/rea-controller/controller.py",
    source: "Existing Local Installation",
    installed: "Installed",
    working: "Unverified",
    integrated: "Not Integrated",
    estimatedStorage: "Existing (0 MB)",
    isFixture: true,
  },
  {
    id: "ghidra",
    displayName: "Ghidra Static Analysis Suite",
    category: "Analysis",
    description: "Headless static analysis and decompilation engine invoked via REA.",
    version: "12.1.3 PUBLIC",
    supportedRange: ">= 11.1, < 13.0",
    environment: "WSL2 Ubuntu",
    installPath: "/home/<user>/tools/ghidra_12.1.3_PUBLIC",
    source: "Existing Local Installation",
    installed: "Installed",
    working: "Unverified",
    integrated: "Needs Config",
    estimatedStorage: "Existing (0 MB)",
    isFixture: true,
  },
  {
    id: "ollama-runtime",
    displayName: "Ollama Local AI Runtime",
    category: "AI Models",
    description: "Local GPU-accelerated LLM inference runtime (qwen2.5-coder:14b, qwen3:8b).",
    version: "0.40.6",
    supportedRange: ">= 0.30",
    environment: "Windows Host",
    installPath: "Local Loopback (127.0.0.1:11434)",
    source: "Existing Local Installation",
    installed: "Installed",
    working: "Unverified",
    integrated: "Not Integrated",
    estimatedStorage: "Existing (0 MB)",
    isFixture: true,
  },
  {
    id: "windows-sandbox",
    displayName: "Windows Sandbox",
    category: "Virtualization",
    description: "Disposable isolated Windows environment for behavioral verification.",
    version: "Windows 11 Built-in",
    supportedRange: "Windows 11 Pro+",
    environment: "Windows Sandbox",
    installPath: "C:\\Windows\\System32\\WindowsSandbox.exe",
    source: "Windows Optional Feature",
    installed: "Installed",
    working: "Unverified",
    integrated: "Needs Config",
    estimatedStorage: "OS Built-in",
    isFixture: true,
  },
  {
    id: "mingw-cross-gxx",
    displayName: "MinGW-w64 C++ Cross Compiler",
    category: "Compilation",
    description: "Optional x86_64-w64-mingw32-g++ toolchain for C++ reconstruction targets.",
    version: null,
    supportedRange: ">= 12.0",
    environment: "WSL2 Ubuntu",
    installPath: null,
    source: "Ubuntu APT (Optional)",
    installed: "Missing",
    working: "Unverified",
    integrated: "Unavailable",
    estimatedStorage: "~185 MB",
    isFixture: true,
  },
];

export const FIXTURE_PIPELINE_STAGES: PipelineStageFixture[] = [
  {
    id: "stage-intake",
    name: "Input Path Validation & Read-Only Snapshot",
    status: "Completed",
    tool: "Antibits Path Validator (Fixture)",
    elapsed: "0.2s",
    progress: 100,
    artifacts: ["manifest.preview.json"],
    message: "Fixture state demonstrating completed stage formatting.",
    isFixture: true,
  },
  {
    id: "stage-discovery",
    name: "Application Discovery & PE Dependency Inventory",
    status: "Waiting for approval",
    tool: "REA Autopilot V2 (Offline in Phase 1)",
    elapsed: "—",
    progress: null,
    artifacts: [],
    message: "Live engine execution activates in Phase 4 after read-only bridge verification.",
    isFixture: true,
  },
  {
    id: "stage-static",
    name: "Gated Static Analysis & Provenance Verification",
    status: "Pending",
    tool: "REA + Ghidra 12.1.3 (Offline in Phase 1)",
    elapsed: "—",
    progress: null,
    artifacts: [],
    message: "Awaiting upstream approval and engine connectivity.",
    isFixture: true,
  },
  {
    id: "stage-sandbox",
    name: "Isolated Behavioral Verification (Windows Sandbox)",
    status: "Unavailable",
    tool: "Windows Sandbox + Separate Approval Gate",
    elapsed: "—",
    progress: null,
    artifacts: [],
    message: "Requires explicit execution approval token (Phase 5).",
    isFixture: true,
  },
];

export const FIXTURE_CODE_SAMPLE = `{
  "_notice": "DEV FIXTURE — Phase 1 UI preview artifact (not from live REA execution)",
  "schemaVersion": "1.0.0",
  "project": {
    "id": "fixture-sample-dll-01",
    "name": "sample_textstats_fixture",
    "preserveOriginalInputs": true
  },
  "inputs": [
    {
      "fileName": "textstats.exe",
      "kind": "executable_pe",
      "readOnly": true,
      "executed": false
    },
    {
      "fileName": "strhelper.dll",
      "kind": "library_dll",
      "readOnly": true,
      "executed": false
    }
  ],
  "plannedBridge": {
    "transport": "fixed-argv-wsl2-cli",
    "engineModified": false,
    "phaseTarget": 4
  }
}`;
