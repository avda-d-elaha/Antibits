import { useEffect, useState } from "react";
import { Check, Copy, FileText, X } from "lucide-react";
import { useDiscoveryStore } from "@/stores/discoveryStore";
import { StatusPill } from "@/components/common/StatusPill";
import {
  capabilityBadge,
  formatEnvironmentLabel,
  formatStorageBytes,
  healthBadge,
  installBadge,
  integrationBadge,
} from "@/features/tool-manager/toolFormatters";

export function ToolDiagnosticModal() {
  const report = useDiscoveryStore((s) => s.diagnosticReport);
  const close = useDiscoveryStore((s) => s.closeDiagnosticReport);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!report) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close, report]);

  if (!report) return null;

  const inst = installBadge(report.tool.installed);
  const hlth = healthBadge(report.tool.working);
  const intg = integrationBadge(report.tool.integrated);

  const handleCopyJson = async () => {
    try {
      await navigator.clipboard.writeText(JSON.stringify(report, null, 2));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Ignore clipboard unavailability in restricted contexts
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Tool Diagnostic Report"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) close();
      }}
    >
      <div className="w-full max-w-2xl max-h-[85vh] bg-panel-elevated border border-border-subtle flex flex-col overflow-hidden">
        <div className="px-4 py-3 border-b border-border-subtle bg-panel-primary flex items-center justify-between shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <FileText className="h-4 w-4 text-accent shrink-0" />
            <span className="text-section font-semibold text-fg-primary truncate">
              Diagnostic Report: {report.tool.displayName}
            </span>
            <span className="font-mono text-[11px] text-fg-muted">{report.diagnosticId}</span>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              onClick={() => void handleCopyJson()}
              className="inline-flex items-center gap-1 px-2.5 py-1 border border-border-subtle bg-panel-secondary text-[11px] text-fg-primary hover:bg-hover"
            >
              {copied ? <Check className="h-3 w-3 text-status-success" /> : <Copy className="h-3 w-3" />}
              {copied ? "Copied JSON" : "Copy JSON"}
            </button>
            <button
              type="button"
              onClick={close}
              aria-label="Close diagnostic report"
              className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-4 text-secondary">
          <div className="flex flex-wrap items-center gap-2">
            <StatusPill variant={inst.variant}>Installed: {inst.label}</StatusPill>
            <StatusPill variant={hlth.variant}>Working: {hlth.label}</StatusPill>
            <StatusPill variant={intg.variant}>Integrated: {intg.label}</StatusPill>
            <StatusPill variant="neutral">{formatEnvironmentLabel(report.tool.environment)}</StatusPill>
          </div>

          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 p-3 bg-panel-primary border border-border-subtle font-mono text-[11px]">
            <div className="text-fg-muted">Identifier</div>
            <div className="text-fg-primary">{report.tool.id}</div>
            <div className="text-fg-muted">Detected Version</div>
            <div className="text-fg-primary">{report.tool.currentVersion ?? "Unavailable"}</div>
            <div className="text-fg-muted">Supported Range</div>
            <div className="text-fg-primary">{report.tool.supportedVersionRange}</div>
            <div className="text-fg-muted">Installation Path</div>
            <div className="text-fg-primary break-all">{report.tool.installationPath ?? "Not located"}</div>
            <div className="text-fg-muted">Source</div>
            <div className="text-fg-primary">{report.tool.installationSource}</div>
            <div className="text-fg-muted">Storage (Est. / Measured)</div>
            <div className="text-fg-primary">
              {formatStorageBytes(report.tool.estimatedStorageBytes)} /{" "}
              {report.tool.measuredStorageBytes != null
                ? formatStorageBytes(report.tool.measuredStorageBytes)
                : "Not measured"}
            </div>
            <div className="text-fg-muted">Last Verified</div>
            <div className="text-fg-primary">{report.tool.lastVerifiedAt ?? "Never"}</div>
          </div>

          {report.tool.failureInfo && (
            <div className="p-3 border border-status-error/40 bg-panel-secondary text-status-error">
              <div className="font-medium mb-1">Failure Information</div>
              <div className="font-mono text-[11px]">{report.tool.failureInfo}</div>
            </div>
          )}

          <div className="space-y-1.5">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">
              Dependent Capabilities ({report.dependentCapabilities.length})
            </div>
            {report.dependentCapabilities.length === 0 ? (
              <p className="text-fg-muted">No mapped capabilities directly depend on this component.</p>
            ) : (
              <div className="space-y-1.5">
                {report.dependentCapabilities.map((cap) => {
                  const badge = capabilityBadge(cap.status);
                  return (
                    <div
                      key={cap.id}
                      className="p-2.5 bg-panel-primary border border-border-subtle flex items-center justify-between gap-2"
                    >
                      <span className="text-fg-primary">{cap.name}</span>
                      <StatusPill variant={badge.variant}>{badge.label}</StatusPill>
                    </div>
                  );
                })}
              </div>
            )}
          </div>

          <div className="space-y-1.5">
            <div className="text-[11px] uppercase tracking-wider text-fg-muted">
              Recommended Actions
            </div>
            <ul className="list-disc list-inside text-fg-secondary space-y-1">
              {report.recommendedActions.map((act, idx) => (
                <li key={idx}>{act}</li>
              ))}
            </ul>
          </div>
        </div>
      </div>
    </div>
  );
}
