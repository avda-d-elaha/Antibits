import {
  FileText,
  FlaskConical,
  FolderTree,
  History,
  Home,
  Play,
  Search,
  Settings,
  Wrench,
} from "lucide-react";
import type { ComponentType } from "react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import type { ActivityId } from "@/types/workspace";

interface ActivityNavItem {
  id: ActivityId;
  label: string;
  icon: ComponentType<{ className?: string }>;
}

const PRIMARY_ITEMS: ActivityNavItem[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "explorer", label: "Project Explorer", icon: FolderTree },
  { id: "search", label: "Search", icon: Search },
  { id: "operations", label: "Operations", icon: Play },
  { id: "cleanroom", label: "Clean-Room Workbench", icon: FlaskConical },
  { id: "tools", label: "Tool Manager", icon: Wrench },
  { id: "reports", label: "Reports", icon: FileText },
  { id: "history", label: "Project History", icon: History },
];

export function ActivityBar() {
  const activeActivity = useWorkspaceStore((s) => s.activeActivity);
  const sidebarVisible = useWorkspaceStore((s) => s.sidebarVisible);
  const setActiveActivity = useWorkspaceStore((s) => s.setActiveActivity);

  const renderItem = (item: ActivityNavItem) => {
    const Icon = item.icon;
    const isActive = activeActivity === item.id && (sidebarVisible || item.id === "settings");
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => setActiveActivity(item.id)}
        title={item.label}
        aria-label={item.label}
        aria-pressed={isActive}
        className={`relative w-full h-11 flex items-center justify-center transition-colors duration-fast ${
          isActive
            ? "text-fg-primary bg-panel-primary/70"
            : "text-fg-muted hover:text-fg-primary hover:bg-hover/60"
        }`}
      >
        {isActive && (
          <span
            aria-hidden="true"
            className="absolute left-0 top-1.5 bottom-1.5 w-[2px] bg-accent"
          />
        )}
        <Icon className="h-[18px] w-[18px]" />
      </button>
    );
  };

  return (
    <aside
      aria-label="Activity Bar"
      className="w-[var(--width-activity-bar)] bg-activity border-r border-border-subtle flex flex-col justify-between py-1 shrink-0 select-none"
    >
      <div className="flex flex-col">{PRIMARY_ITEMS.map(renderItem)}</div>
      <div className="flex flex-col border-t border-border-subtle pt-1">
        {renderItem({ id: "settings", label: "Settings", icon: Settings })}
      </div>
    </aside>
  );
}
