import { useState } from "react";
import { Bell, Cpu, HardDrive, Layers, MemoryStick, Plug, Sparkles } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { useSettingsStore } from "@/stores/settingsStore";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { useEngineStore } from "@/stores/engineStore";
import { useJobStore } from "@/stores/jobStore";
import { useAiStore } from "@/stores/aiStore";

export function StatusBar() {
  const engineStatus = useWorkspaceStore((s) => s.engineStatus);
  const metrics = useWorkspaceStore((s) => s.metrics);
  const notifications = useWorkspaceStore((s) => s.notifications);
  const clearNotifications = useWorkspaceStore((s) => s.clearNotifications);
  const openTab = useWorkspaceStore((s) => s.openTab);
  const monitoringEnabled = useSettingsStore((s) => s.settings.performance.enableResourceMonitoring);
  const cachedProfile = useDiscoveryStore((s) => s.bundle.systemProfile);
  const engineHealth = useEngineStore((s) => s.health);
  const engineRunning = useEngineStore((s) => s.running);
  const engineRuns = useEngineStore((s) => s.runs);
  const pipelineJobs = useJobStore((s) => s.jobs);
  const aiRuntime = useAiStore((s) => s.runtime);
  const selectedAiModel = useAiStore((s) => s.selectedModel);
  const toggleAssistant = useWorkspaceStore((s) => s.toggleAssistant);

  const activePipelineCount = pipelineJobs.filter(
    (j) => j.status === "running" || j.status === "queued"
  ).length;
  const interruptedCount = pipelineJobs.filter((j) => j.status === "interrupted").length;

  const [notifOpen, setNotifOpen] = useState(false);

  const effectiveState = engineHealth?.status.state ?? engineStatus?.state;
  const isConnected =
    effectiveState === "connected_read_only" || effectiveState === "connected_controlled";

  const engineLabel = isConnected
    ? "Engine: Connected (Read-Only)"
    : engineHealth?.offlineForcedBySetting
      ? "Engine: Offline-Only"
      : cachedProfile?.reaInstallation.detected
        ? "Engine: Offline (REA Detected)"
        : "Engine: Offline";

  const aiLabel = aiRuntime?.reachable && selectedAiModel
    ? `AI: ${selectedAiModel}`
    : aiRuntime?.installed
      ? "AI: Ollama Stopped"
      : cachedProfile?.ollamaReachable
        ? `AI: ${cachedProfile.ollamaModels.length} local model${cachedProfile.ollamaModels.length === 1 ? "" : "s"}`
        : "AI: Offline";

  const ramDisplay =
    monitoringEnabled && metrics && metrics.ramTotalMb > 0
      ? `${(metrics.ramUsedMb / 1024).toFixed(1)} / ${(metrics.ramTotalMb / 1024).toFixed(1)} GB`
      : "N/A";

  const cpuDisplay =
    monitoringEnabled && metrics && metrics.ramTotalMb > 0
      ? `${metrics.cpuUsagePercent.toFixed(0)}%`
      : "N/A";

  const diskDisplay =
    metrics?.systemDriveFreeGb != null ? `${metrics.systemDriveFreeGb.toFixed(1)} GB free` : "N/A";

  return (
    <footer
      aria-label="Status Bar"
      className="h-[var(--height-statusbar)] bg-activity border-t border-border-subtle px-2.5 flex items-center justify-between gap-3 text-[11px] font-mono text-fg-secondary select-none shrink-0 relative z-30"
    >
      {/* Left: Engine, Environment, AI Model, Jobs */}
      <div className="flex items-center gap-3 min-w-0 overflow-hidden">
        <button
          type="button"
          onClick={() => openTab("execution-plan")}
          className="inline-flex items-center gap-1.5 hover:text-fg-primary transition-colors duration-fast shrink-0"
          title={engineHealth?.status.summary ?? engineStatus?.summary ?? "Engine offline"}
        >
          <Plug
            className={`h-3 w-3 ${isConnected ? "text-status-success" : "text-status-warning"}`}
          />
          <span>{engineLabel}</span>
        </button>

        <span className="text-border-subtle hidden xl:inline">|</span>

        <span className="truncate hidden xl:inline">
          Env: {metrics?.osLabel ?? "Windows x86_64"}
        </span>

        <span className="text-border-subtle hidden md:inline">|</span>

        <button
          type="button"
          onClick={toggleAssistant}
          className="hidden md:inline-flex items-center gap-1 text-fg-secondary hover:text-fg-primary shrink-0"
          title={aiRuntime?.statusMessage ?? "Toggle Local AI Assistant"}
        >
          <Sparkles
            className={`h-3 w-3 ${aiRuntime?.reachable ? "text-accent" : "text-fg-muted"}`}
          />
          {aiLabel}
        </button>

        <span className="text-border-subtle hidden lg:inline">|</span>

        <button
          type="button"
          onClick={() => openTab("operation-progress")}
          className="hidden lg:inline-flex items-center gap-1 shrink-0 hover:text-fg-primary transition-colors duration-fast"
          title="Open Visual Execution Pipeline & Job History"
        >
          <Layers
            className={`h-3 w-3 ${
              activePipelineCount > 0 || engineRunning
                ? "text-status-info"
                : interruptedCount > 0
                  ? "text-status-warning"
                  : "text-fg-muted"
            }`}
          />
          {activePipelineCount > 0 || engineRunning
            ? `Jobs: ${activePipelineCount + (engineRunning ? 1 : 0)} active`
            : interruptedCount > 0
              ? `Jobs: ${interruptedCount} interrupted`
              : `Jobs: ${pipelineJobs.length} (${engineRuns.length} runs)`}
        </button>
      </div>

      {/* Right: Host Resource Metrics & Notifications */}
      <div className="flex items-center gap-3 shrink-0">
        <span className="inline-flex items-center gap-1" title="Measured host CPU utilization">
          <Cpu className="h-3 w-3 text-fg-muted" />
          CPU {cpuDisplay}
        </span>

        <span className="hidden sm:inline-flex items-center gap-1" title="Measured host RAM usage">
          <MemoryStick className="h-3 w-3 text-fg-muted" />
          RAM {ramDisplay}
        </span>

        <span
          className="hidden xl:inline text-fg-muted"
          title={metrics?.gpuStatusNote ?? "GPU utilization metric unavailable on host"}
        >
          GPU: N/A
        </span>

        <span className="hidden md:inline-flex items-center gap-1" title="Available space on primary drive">
          <HardDrive className="h-3 w-3 text-fg-muted" />
          {diskDisplay}
        </span>

        <button
          type="button"
          onClick={() => setNotifOpen((v) => !v)}
          aria-label="Notifications"
          className="inline-flex items-center gap-1 px-1 hover:text-fg-primary hover:bg-hover transition-colors duration-fast"
        >
          <Bell className="h-3 w-3" />
          <span>{notifications.length}</span>
        </button>
      </div>

      {notifOpen && (
        <div
          role="region"
          aria-label="Notifications drawer"
          className="absolute right-2 bottom-[28px] w-80 max-h-72 bg-panel-elevated border border-border-subtle shadow-2xl flex flex-col font-sans"
        >
          <div className="px-3 py-2 border-b border-border-subtle flex items-center justify-between bg-panel-primary">
            <span className="text-secondary font-medium text-fg-primary">Notifications</span>
            {notifications.length > 0 && (
              <button
                type="button"
                onClick={clearNotifications}
                className="text-[11px] text-fg-muted hover:text-fg-primary"
              >
                Clear all
              </button>
            )}
          </div>
          <div className="overflow-y-auto divide-y divide-border-subtle">
            {notifications.length === 0 ? (
              <div className="p-4 text-center text-secondary text-fg-muted">
                No notifications.
              </div>
            ) : (
              notifications.map((n) => (
                <div key={n.id} className="p-2.5 space-y-0.5 text-secondary">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-medium text-fg-primary">{n.title}</span>
                    <span className="font-mono text-[10px] text-fg-muted">{n.timestamp}</span>
                  </div>
                  <p className="text-fg-secondary text-[12px]">{n.message}</p>
                </div>
              ))
            )}
          </div>
        </div>
      )}
    </footer>
  );
}
