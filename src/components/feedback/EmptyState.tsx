import type { ReactNode } from "react";

interface EmptyStateProps {
  icon: ReactNode;
  title: string;
  description: string;
  badge?: string;
  actions?: ReactNode;
}

export function EmptyState({ icon, title, description, badge, actions }: EmptyStateProps) {
  return (
    <div className="flex flex-col items-center justify-center text-center px-6 py-10 max-w-md mx-auto">
      <div className="h-9 w-9 flex items-center justify-center border border-border-subtle bg-panel-secondary text-fg-secondary mb-3">
        {icon}
      </div>
      {badge && (
        <span className="mb-2 font-mono text-[11px] uppercase tracking-wider px-2 py-0.5 border border-border-subtle bg-panel-secondary text-fg-muted">
          {badge}
        </span>
      )}
      <h3 className="text-section font-medium text-fg-primary">{title}</h3>
      <p className="mt-1 text-secondary text-fg-secondary leading-relaxed">{description}</p>
      {actions && <div className="mt-4 flex flex-wrap items-center justify-center gap-2">{actions}</div>}
    </div>
  );
}
