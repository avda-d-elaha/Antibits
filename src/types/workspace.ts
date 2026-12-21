export type ActivityId =
  | "home"
  | "explorer"
  | "search"
  | "operations"
  | "cleanroom"
  | "tools"
  | "reports"
  | "history"
  | "settings";

export type TabKind =
  | "welcome"
  | "project-overview"
  | "file-info"
  | "execution-plan"
  | "operation-progress"
  | "cleanroom"
  | "results"
  | "code-viewer"
  | "reports"
  | "tool-manager"
  | "settings";

export type BottomPanelTab =
  | "output"
  | "logs"
  | "problems"
  | "tasks"
  | "diagnostics"
  | "build";

export type SettingsCategory =
  | "general"
  | "appearance"
  | "engine"
  | "ai"
  | "tools"
  | "workspace"
  | "performance"
  | "privacy"
  | "about";

export interface WorkspaceTab {
  id: string;
  kind: TabKind;
  title: string;
  dirty?: boolean;
  closable?: boolean;
  subtitle?: string;
}

export interface NotificationItem {
  id: string;
  level: "info" | "success" | "warning" | "error";
  title: string;
  message: string;
  timestamp: string;
  diagnosticId?: string;
}

export type ToolCategory =
  | "Core Infrastructure"
  | "Analysis"
  | "Development"
  | "Compilation"
  | "Diagnostics"
  | "Testing"
  | "Virtualization"
  | "AI Models"
  | "Runtime Dependencies"
  | "Utilities";

export interface ToolRegistryItem {
  id: string;
  displayName: string;
  category: ToolCategory;
  description: string;
  version: string | null;
  supportedRange: string;
  environment: "Windows Host" | "WSL2 Ubuntu" | "Windows Sandbox";
  installPath: string | null;
  source: string;
  installed: "Installed" | "Missing" | "Unscanned";
  working: "Working" | "Degraded" | "Broken" | "Unverified";
  integrated: "Integrated" | "Needs Config" | "Not Integrated" | "Unavailable";
  estimatedStorage: string;
  isFixture: true;
}

export type JobStageStatus =
  | "Pending"
  | "Waiting for approval"
  | "Queued"
  | "Running"
  | "Paused"
  | "Completed"
  | "Failed"
  | "Cancelled"
  | "Skipped"
  | "Interrupted"
  | "Unavailable";

export interface PipelineStageFixture {
  id: string;
  name: string;
  status: JobStageStatus;
  tool: string;
  elapsed: string;
  progress: number | null;
  artifacts: string[];
  message: string;
  isFixture: true;
}
