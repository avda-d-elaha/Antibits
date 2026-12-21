import { useEffect, useState } from "react";
import {
  Download,
  FileCode2,
  FileJson,
  FileText,
  RefreshCw,
  Search,
  ShieldAlert,
  Sparkles,
  Wifi,
  WifiOff,
} from "lucide-react";
import { useEngineStore } from "@/stores/engineStore";
import { useAiStore } from "@/stores/aiStore";
import { ipc } from "@/services/ipc";
import { StatusPill } from "@/components/common/StatusPill";
import { ErrorBanner } from "@/components/feedback/ErrorBanner";
import { EmptyState } from "@/components/feedback/EmptyState";
import type { ReaArtifactSource } from "@/types/engine";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function ReportsView() {
  const artifactsResponse = useEngineStore((s) => s.artifactsResponse);
  const loadingArtifacts = useEngineStore((s) => s.loadingArtifacts);
  const selectedArtifactId = useEngineStore((s) => s.selectedArtifactId);
  const activeArtifactContent = useEngineStore((s) => s.activeArtifactContent);
  const loadingArtifactContent = useEngineStore((s) => s.loadingArtifactContent);
  const sourceFilter = useEngineStore((s) => s.artifactSourceFilter);
  const setSourceFilter = useEngineStore((s) => s.setArtifactSourceFilter);
  const search = useEngineStore((s) => s.artifactSearch);
  const setSearch = useEngineStore((s) => s.setArtifactSearch);
  const loadArtifacts = useEngineStore((s) => s.loadArtifacts);
  const openArtifact = useEngineStore((s) => s.openArtifact);
  const exportActiveArtifact = useEngineStore((s) => s.exportActiveArtifact);
  const error = useEngineStore((s) => s.error);
  const clearError = useEngineStore((s) => s.clearError);
  const askAboutContext = useAiStore((s) => s.askAboutContext);

  const [exportPathInput, setExportPathInput] = useState("");
  const [exportInlineOpen, setExportInlineOpen] = useState(false);

  useEffect(() => {
    if (!artifactsResponse && !loadingArtifacts) {
      void loadArtifacts();
    }
  }, [artifactsResponse, loadingArtifacts, loadArtifacts]);

  const allArtifacts = artifactsResponse?.artifacts ?? [];
  const filtered = allArtifacts.filter((item) => {
    if (sourceFilter !== "all" && item.source !== sourceFilter) return false;
    if (!search.trim()) return true;
    const q = search.trim().toLowerCase();
    return (
      item.title.toLowerCase().includes(q) ||
      item.relativeGroup.toLowerCase().includes(q) ||
      item.category.toLowerCase().includes(q)
    );
  });

  const handleExportClick = async () => {
    if (!activeArtifactContent) return;
    const picked = await ipc.saveFileDialog(
      "Export Read-Only Report",
      activeArtifactContent.title,
      "Report File",
      [activeArtifactContent.format === "json" ? "json" : "txt", "md", "log"]
    );
    if (picked) {
      await exportActiveArtifact(picked, true);
    } else {
      setExportInlineOpen((v) => !v);
    }
  };

  const handleManualExport = async () => {
    if (!exportPathInput.trim()) return;
    const ok = await exportActiveArtifact(exportPathInput.trim(), false);
    if (ok) {
      setExportPathInput("");
      setExportInlineOpen(false);
    }
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      {/* Top Bar */}
      <div className="px-5 py-3 border-b border-border-subtle bg-panel-secondary flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <h1 className="text-section font-semibold text-fg-primary">
              Existing REA Artifacts &amp; Reports
            </h1>
            <StatusPill variant="neutral">Read-Only</StatusPill>
            {artifactsResponse && (
              <StatusPill variant={artifactsResponse.wslOnline ? "success" : "warning"}>
                {artifactsResponse.wslOnline ? (
                  <span className="inline-flex items-center gap-1">
                    <Wifi className="h-3 w-3" /> WSL + Local
                  </span>
                ) : (
                  <span className="inline-flex items-center gap-1">
                    <WifiOff className="h-3 w-3" /> Offline-Capable Local
                  </span>
                )}
              </StatusPill>
            )}
          </div>
          <p className="text-[12px] text-fg-muted">
            Browse verified REA Autopilot reports, Windows sandbox outputs, and persisted Antibits
            read-only runs. Local reports remain accessible when REA is offline.
          </p>
        </div>

        <button
          type="button"
          onClick={() => void loadArtifacts()}
          disabled={loadingArtifacts}
          className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loadingArtifacts ? "animate-spin" : ""}`} />
          Refresh Artifacts
        </button>
      </div>

      {error && (
        <div className="px-5 pt-3 shrink-0">
          <ErrorBanner error={error} onDismiss={clearError} />
        </div>
      )}

      {/* Main Split Area */}
      <div className="flex-1 min-h-0 flex overflow-hidden">
        {/* Left Artifact List */}
        <div className="w-64 shrink-0 border-r border-border-subtle bg-sidebar flex flex-col min-h-0">
          <div className="p-2.5 border-b border-border-subtle space-y-2 shrink-0">
            <div className="relative">
              <Search className="h-3.5 w-3.5 text-fg-muted absolute left-2.5 top-2" />
              <input
                type="text"
                aria-label="Filter artifacts and reports"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Filter reports..."
                className="w-full h-7 pl-8 pr-2 bg-panel-primary border border-border-subtle text-[12px] text-fg-primary placeholder:text-fg-muted focus:border-accent focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap gap-1">
              {(
                [
                  { id: "all", label: `All (${allArtifacts.length})` },
                  { id: "antibits_run", label: "Antibits Runs" },
                  { id: "windows_sandbox", label: "Windows" },
                  { id: "wsl_rea", label: "WSL REA" },
                ] as { id: "all" | ReaArtifactSource; label: string }[]
              ).map((tab) => (
                <button
                  key={tab.id}
                  type="button"
                  onClick={() => setSourceFilter(tab.id)}
                  className={`px-2 py-0.5 text-[11px] border transition-colors duration-fast ${
                    sourceFilter === tab.id
                      ? "border-accent bg-accent-muted text-fg-primary"
                      : "border-border-subtle bg-panel-primary text-fg-muted hover:text-fg-secondary"
                  }`}
                >
                  {tab.label}
                </button>
              ))}
            </div>
          </div>

          <div className="flex-1 overflow-y-auto divide-y divide-border-subtle">
            {loadingArtifacts && allArtifacts.length === 0 ? (
              <div className="p-4 text-[12px] text-fg-muted">Scanning allowlisted REA roots...</div>
            ) : filtered.length === 0 ? (
              <div className="p-4 text-[12px] text-fg-muted">
                No matching read-only artifacts found.
              </div>
            ) : (
              filtered.map((item) => {
                const selected = item.id === selectedArtifactId;
                return (
                  <button
                    key={item.id}
                    type="button"
                    onClick={() => void openArtifact(item.id)}
                    className={`w-full text-left p-2.5 space-y-1 transition-colors duration-fast ${
                      selected
                        ? "bg-accent-muted border-l-2 border-accent"
                        : "hover:bg-hover"
                    }`}
                  >
                    <div className="flex items-center gap-1.5 min-w-0">
                      {item.format === "json" ? (
                        <FileJson className="h-3.5 w-3.5 text-status-info shrink-0" />
                      ) : item.format === "source" ? (
                        <FileCode2 className="h-3.5 w-3.5 text-accent shrink-0" />
                      ) : (
                        <FileText className="h-3.5 w-3.5 text-fg-muted shrink-0" />
                      )}
                      <span className="text-[12px] font-medium text-fg-primary truncate">
                        {item.title}
                      </span>
                    </div>
                    <div className="font-mono text-[10px] text-fg-muted truncate">
                      {item.relativeGroup}
                    </div>
                    <div className="flex items-center justify-between text-[10px] text-fg-muted">
                      <span>{item.category}</span>
                      <span className="font-mono">{formatBytes(item.sizeBytes)}</span>
                    </div>
                  </button>
                );
              })
            )}
          </div>
        </div>

        {/* Right Inspection Pane */}
        <div className="flex-1 min-w-0 flex flex-col overflow-hidden bg-panel-primary">
          {loadingArtifactContent ? (
            <div className="h-full flex items-center justify-center text-secondary text-fg-muted">
              Loading read-only artifact preview...
            </div>
          ) : !activeArtifactContent ? (
            <div className="h-full flex items-center justify-center">
              <EmptyState
                icon={<FileText className="h-4 w-4" />}
                badge="Offline-Capable Viewer"
                title="Select a Report or Artifact"
                description="Choose an existing REA report, Windows sandbox output, or Antibits run record from the list to inspect its read-only contents."
              />
            </div>
          ) : (
            <div className="flex-1 min-h-0 flex flex-col overflow-hidden">
              {/* Artifact Header */}
              <div className="p-4 border-b border-border-subtle bg-panel-secondary space-y-2.5 shrink-0">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex items-center gap-2">
                      <h2 className="text-section font-semibold text-fg-primary truncate">
                        {activeArtifactContent.title}
                      </h2>
                      <StatusPill variant="info">
                        {activeArtifactContent.format.toUpperCase()}
                      </StatusPill>
                      {activeArtifactContent.truncated && (
                        <StatusPill variant="warning">Truncated at 256 KB</StatusPill>
                      )}
                    </div>
                    <div className="font-mono text-[11px] text-fg-muted break-all">
                      {activeArtifactContent.displayPath} · {formatBytes(activeArtifactContent.sizeBytes)}
                    </div>
                  </div>

                  <div className="flex items-center gap-2 shrink-0">
                    <button
                      type="button"
                      onClick={() =>
                        void askAboutContext(
                          `Summarize the key technical findings in '${activeArtifactContent.title}' and suggest any safe read-only next steps.`,
                          {
                            id: `report-${activeArtifactContent.id}`,
                            kind: "report",
                            label: activeArtifactContent.title,
                            sourcePath: activeArtifactContent.displayPath,
                            content: activeArtifactContent.content.slice(0, 6000),
                            truncated:
                              activeArtifactContent.content.length > 6000 ||
                              activeArtifactContent.truncated,
                          }
                        )
                      }
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-accent/60 bg-accent-muted text-secondary text-fg-primary hover:bg-accent hover:text-white transition-colors duration-fast"
                    >
                      <Sparkles className="h-3.5 w-3.5" />
                      Explain with AI
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleExportClick()}
                      className="inline-flex items-center gap-1.5 px-3 py-1.5 border border-border-subtle bg-panel-primary text-secondary text-fg-primary hover:bg-hover shrink-0"
                    >
                      <Download className="h-3.5 w-3.5 text-accent" />
                      Export Report
                    </button>
                  </div>
                </div>

                {exportInlineOpen && (
                  <div className="flex items-center gap-2 pt-1">
                    <input
                      type="text"
                      aria-label="Export destination path"
                      value={exportPathInput}
                      onChange={(e) => setExportPathInput(e.target.value)}
                      placeholder="C:\Users\...\exported_report.json"
                      className="flex-1 h-7 px-2 bg-app border border-border-subtle font-mono text-[12px] text-fg-primary"
                    />
                    <button
                      type="button"
                      onClick={() => void handleManualExport()}
                      className="px-2.5 h-7 bg-accent text-white text-[12px]"
                    >
                      Save Copy
                    </button>
                  </div>
                )}

                {/* Untrusted Data Safety Notice */}
                <div className="px-2.5 py-1.5 bg-panel-primary border border-border-subtle flex items-center gap-2 text-[11px] text-fg-muted">
                  <ShieldAlert className="h-3.5 w-3.5 text-status-info shrink-0" />
                  <span>{activeArtifactContent.untrustedDataNotice}</span>
                </div>

                {/* Extracted Structured Highlights */}
                {activeArtifactContent.highlights.length > 0 && (
                  <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
                    {activeArtifactContent.highlights.map(([k, v]) => (
                      <div
                        key={k}
                        className="p-2 bg-panel-primary border border-border-subtle min-w-0"
                      >
                        <div className="text-[10px] uppercase text-fg-muted truncate">{k}</div>
                        <div className="font-mono text-[12px] text-fg-primary truncate mt-0.5">
                          {v}
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Bounded Read-Only Monospace Content */}
              <div className="flex-1 min-h-0 overflow-auto p-4 bg-app">
                <pre className="font-mono text-[12px] leading-relaxed text-fg-primary whitespace-pre-wrap break-words">
                  {activeArtifactContent.content}
                </pre>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
