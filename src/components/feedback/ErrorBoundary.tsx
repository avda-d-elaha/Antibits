import React from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";

interface ErrorBoundaryProps {
  panelName: string;
  children: React.ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  errorMessage: string;
}

/**
 * Isolated panel-level React Error Boundary so an unexpected rendering exception inside one pane
 * (Sidebar, Workspace, or AI Assistant) never crashes the entire desktop application.
 */
export class ErrorBoundary extends React.Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, errorMessage: "" };
  }

  static getDerivedStateFromError(error: Error): ErrorBoundaryState {
    return {
      hasError: true,
      errorMessage: error?.message || "Unexpected interface rendering error.",
    };
  }

  override componentDidCatch(error: Error) {
    // Keep failure diagnosable without crashing sibling panes
    console.error(`[Antibits ErrorBoundary:${this.props.panelName}]`, error);
  }

  override render() {
    if (this.state.hasError) {
      return (
        <div
          role="alert"
          className="h-full w-full flex items-center justify-center p-4 bg-panel-primary"
        >
          <div className="max-w-md w-full p-4 bg-panel-secondary border border-status-error/40 space-y-2.5">
            <div className="flex items-center gap-2 text-status-error font-medium text-secondary">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>{this.props.panelName} encountered a rendering error</span>
            </div>
            <p className="text-[12px] text-fg-secondary break-words">
              {this.state.errorMessage}
            </p>
            <p className="text-[11px] text-fg-muted">
              Other workspace panels and active project data remain unaffected.
            </p>
            <button
              type="button"
              onClick={() => this.setState({ hasError: false, errorMessage: "" })}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 bg-panel-primary border border-border-subtle text-secondary text-fg-primary hover:bg-hover"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Reload {this.props.panelName}
            </button>
          </div>
        </div>
      );
    }

    return this.props.children;
  }
}
