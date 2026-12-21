import { useEffect } from "react";
import { X } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import { StatusPill } from "@/components/common/StatusPill";
import { AntibitsLogo, GitHubMarkIcon } from "@/components/common/AntibitsLogo";
import { ipc } from "@/services/ipc";

export function AboutDialog() {
  const open = useWorkspaceStore((s) => s.aboutDialogOpen);
  const setOpen = useWorkspaceStore((s) => s.setAboutDialogOpen);
  const metadata = useWorkspaceStore((s) => s.metadata);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, setOpen]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60"
      role="dialog"
      aria-modal="true"
      aria-labelledby="about-dialog-title"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) setOpen(false);
      }}
    >
      <div className="w-full max-w-lg bg-panel-elevated border border-border-subtle">
        <div className="flex items-center justify-between px-4 py-3 border-b border-border-subtle bg-panel-primary">
          <div className="flex items-center gap-2">
            <span id="about-dialog-title" className="inline-flex items-center">
              <AntibitsLogo variant="compact" />
            </span>
            <StatusPill variant="accent">v{metadata?.version ?? "0.1.0"}</StatusPill>
            <StatusPill variant="neutral">AGPL-3.0</StatusPill>
          </div>
          <button
            type="button"
            onClick={() => setOpen(false)}
            aria-label="Close About dialog"
            className="p-1 text-fg-muted hover:text-fg-primary hover:bg-hover"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="p-4 space-y-3 text-secondary text-fg-secondary">
          <p className="text-fg-primary">
            Standalone local-first Windows 11 workstation for authorized software analysis, offline binary diagnostics, environment remediation, and two-wall clean-room engineering.
          </p>
          <div className="grid grid-cols-2 gap-2 p-3 bg-panel-primary border border-border-subtle font-mono text-[11px]">
            <div className="text-fg-muted">Founded &amp; Developed By</div>
            <div className="text-fg-primary font-semibold">PeerG</div>
            <div className="text-fg-muted">License</div>
            <div className="text-fg-primary">GNU AGPL-3.0</div>
            <div className="text-fg-muted">Runtime Target</div>
            <div className="text-fg-primary">
              {metadata?.platform ?? "windows"} ({metadata?.arch ?? "x86_64"})
            </div>
            <div className="text-fg-muted">Engine Bridge</div>
            <div className={metadata?.liveEngineExecution ? "text-status-success" : "text-status-warning"}>
              {metadata?.liveEngineExecution
                ? "Connected (Read-Only WSL2 Bridge)"
                : "Offline (Local Mode Ready)"}
            </div>
            <div className="text-fg-muted">Telemetry</div>
            <div className="text-status-success">Disabled (Local-Only)</div>
          </div>
          <div className="p-2.5 bg-panel-primary border border-status-warning/30 text-[11px] text-fg-muted leading-relaxed">
            <strong className="text-fg-primary">Legal Disclaimer:</strong> Provided &ldquo;AS IS&rdquo; strictly for authorized diagnostics, compatibility verification, and clean-room engineering. <strong className="text-fg-primary">PeerG</strong> assumes zero liability for any illegal or unauthorized use.
          </div>
          <div className="flex items-center justify-between pt-1">
            <span className="text-[11px] text-fg-muted font-mono">
              Tauri 2 · Rust · React 18 · SQLite v{metadata?.schemaVersion ?? 9}
            </span>
            <button
              type="button"
              onClick={() => void ipc.openGithubRepository()}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 border border-border-subtle bg-panel-primary text-[11px] text-fg-primary hover:border-[#00E5A3]/60 hover:bg-hover"
            >
              <GitHubMarkIcon className="h-3.5 w-3.5" />
              <span>GitHub Repository</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
