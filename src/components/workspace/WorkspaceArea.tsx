import { Panel, PanelGroup, PanelResizeHandle } from "react-resizable-panels";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { TabBar } from "@/components/workspace/TabBar";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { HomeView } from "@/features/imports/HomeView";
import { FileInfoView } from "@/features/imports/FileInfoView";
import { ProjectOverviewView } from "@/features/projects/ProjectOverviewView";
import { CodeViewerView } from "@/features/projects/CodeViewerView";
import { ExecutionPlanView } from "@/features/engine/ExecutionPlanView";
import { OperationProgressView } from "@/features/jobs/OperationProgressView";
import { CleanRoomWorkbenchView } from "@/features/cleanroom/CleanRoomWorkbenchView";
import { ToolManagerView } from "@/features/tool-manager/ToolManagerView";
import { ReportsView } from "@/features/reports/ReportsView";
import { SettingsView } from "@/features/settings/SettingsView";
import type { TabKind } from "@/types/workspace";

function renderView(kind: TabKind | undefined) {
  switch (kind) {
    case "welcome":
      return <HomeView />;
    case "project-overview":
      return <ProjectOverviewView />;
    case "file-info":
      return <FileInfoView />;
    case "execution-plan":
      return <ExecutionPlanView />;
    case "operation-progress":
    case "results":
      return <OperationProgressView />;
    case "cleanroom":
      return <CleanRoomWorkbenchView />;
    case "code-viewer":
      return <CodeViewerView />;
    case "reports":
      return <ReportsView />;
    case "tool-manager":
      return <ToolManagerView />;
    case "settings":
      return <SettingsView />;
    default:
      return <HomeView />;
  }
}

export function WorkspaceArea() {
  const tabs = useWorkspaceStore((s) => s.tabs);
  const activeTabId = useWorkspaceStore((s) => s.activeTabId);
  const secondaryTabId = useWorkspaceStore((s) => s.secondaryTabId);
  const splitViewEnabled = useWorkspaceStore((s) => s.splitViewEnabled);
  const setActiveTab = useWorkspaceStore((s) => s.setActiveTab);
  const setSecondaryTab = useWorkspaceStore((s) => s.setSecondaryTab);
  const simulatedErrorBanner = useWorkspaceStore((s) => s.simulatedErrorBanner);
  const clearDemoErrorState = useWorkspaceStore((s) => s.clearDemoErrorState);

  const primaryTab = tabs.find((t) => t.id === activeTabId) ?? tabs[0];
  const secondaryTab = tabs.find((t) => t.id === secondaryTabId) ?? tabs[1] ?? tabs[0];

  return (
    <main
      aria-label="Central Workspace"
      className="h-full bg-panel-primary flex flex-col overflow-hidden"
    >
      {simulatedErrorBanner && (
        <div className="p-2 border-b border-border-subtle bg-app shrink-0">
          <ErrorBanner
            error={simulatedErrorBanner}
            onRetry={clearDemoErrorState}
            onDismiss={clearDemoErrorState}
          />
        </div>
      )}

      {!splitViewEnabled ? (
        <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
          <TabBar pane="primary" activeId={primaryTab?.id ?? null} onSelect={setActiveTab} />
          <div className="flex-1 min-h-0 overflow-hidden">{renderView(primaryTab?.kind)}</div>
        </div>
      ) : (
        <PanelGroup direction="horizontal" className="flex-1 min-h-0">
          <Panel defaultSize={55} minSize={25} className="flex flex-col min-w-0 overflow-hidden">
            <TabBar pane="primary" activeId={primaryTab?.id ?? null} onSelect={setActiveTab} />
            <div className="flex-1 min-h-0 overflow-hidden">{renderView(primaryTab?.kind)}</div>
          </Panel>
          <PanelResizeHandle className="ab-resize-handle-h" />
          <Panel defaultSize={45} minSize={25} className="flex flex-col min-w-0 overflow-hidden">
            <TabBar pane="secondary" activeId={secondaryTab?.id ?? null} onSelect={setSecondaryTab} />
            <div className="flex-1 min-h-0 overflow-hidden">{renderView(secondaryTab?.kind)}</div>
          </Panel>
        </PanelGroup>
      )}
    </main>
  );
}
