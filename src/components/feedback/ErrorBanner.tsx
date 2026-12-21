import { useState } from "react";
import { AlertTriangle, ChevronDown, ChevronRight, RefreshCw, X } from "lucide-react";
import type { AppErrorPayload } from "@/types/ipc";

interface ErrorBannerProps {
  error: AppErrorPayload;
  onRetry?: () => void;
  onDismiss?: () => void;
}

export function ErrorBanner({ error, onRetry, onDismiss }: ErrorBannerProps) {
  const [showDetails, setShowDetails] = useState(false);

  return (
    <div
      role="alert"
      className="border border-status-error/40 bg-panel-secondary px-3 py-2.5 text-app"
    >
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-2.5 min-w-0">
          <AlertTriangle className="h-4 w-4 text-status-error shrink-0 mt-0.5" />
          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-medium text-fg-primary">{error.message}</span>
              <span className="font-mono text-[11px] px-1.5 py-0.5 bg-panel-elevated text-fg-secondary border border-border-subtle">
                {error.code}
              </span>
              <span className="font-mono text-[11px] text-fg-muted">
                ID: {error.diagnosticId}
              </span>
            </div>
            <p className="text-secondary text-fg-secondary">
              <span className="text-fg-muted">Suggested recovery: </span>
              {error.suggestedRecovery}
            </p>
            <div className="flex items-center gap-3 pt-0.5">
              <button
                type="button"
                onClick={() => setShowDetails((v) => !v)}
                className="inline-flex items-center gap-1 text-secondary text-fg-muted hover:text-fg-primary transition-colors duration-fast"
              >
                {showDetails ? (
                  <ChevronDown className="h-3.5 w-3.5" />
                ) : (
                  <ChevronRight className="h-3.5 w-3.5" />
                )}
                Technical details
              </button>
              {error.retryable && onRetry && (
                <button
                  type="button"
                  onClick={onRetry}
                  className="inline-flex items-center gap-1 text-secondary text-accent hover:underline"
                >
                  <RefreshCw className="h-3 w-3" />
                  Retry
                </button>
              )}
            </div>
            {showDetails && (
              <pre className="mt-1.5 p-2 bg-app border border-border-subtle font-mono text-[11px] text-fg-secondary overflow-x-auto whitespace-pre-wrap">
                {error.technicalDetails}
              </pre>
            )}
          </div>
        </div>
        {onDismiss && (
          <button
            type="button"
            onClick={onDismiss}
            aria-label="Dismiss error"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover transition-colors duration-fast"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        )}
      </div>
    </div>
  );
}
