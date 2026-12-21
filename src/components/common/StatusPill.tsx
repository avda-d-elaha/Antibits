import type { ReactNode } from "react";

export type PillVariant = "success" | "warning" | "error" | "info" | "neutral" | "accent" | "fixture";

const VARIANT_CLASSES: Record<PillVariant, string> = {
  success: "text-status-success border-status-success/35 bg-status-success/10",
  warning: "text-status-warning border-status-warning/35 bg-status-warning/10",
  error: "text-status-error border-status-error/35 bg-status-error/10",
  info: "text-status-info border-status-info/35 bg-status-info/10",
  accent: "text-accent border-accent/40 bg-accent-muted",
  fixture: "text-status-warning border-status-warning/40 bg-status-warning/10 font-mono uppercase tracking-wide",
  neutral: "text-fg-secondary border-border-subtle bg-panel-secondary",
};

interface StatusPillProps {
  variant?: PillVariant;
  children: ReactNode;
  className?: string;
}

export function StatusPill({ variant = "neutral", children, className = "" }: StatusPillProps) {
  return (
    <span
      className={`inline-flex items-center gap-1 px-1.5 py-0.5 text-[11px] leading-tight border ${VARIANT_CLASSES[variant]} ${className}`}
    >
      {children}
    </span>
  );
}
