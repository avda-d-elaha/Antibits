import { useEffect, useRef, useState } from "react";
import { Columns2, X } from "lucide-react";
import { useWorkspaceStore } from "@/stores/workspaceStore";
import type { WorkspaceTab } from "@/types/workspace";

interface TabBarProps {
  pane: "primary" | "secondary";
  activeId: string | null;
  onSelect: (id: string) => void;
}

export function TabBar({ pane, activeId, onSelect }: TabBarProps) {
  const tabs = useWorkspaceStore((s) => s.tabs);
  const requestCloseTab = useWorkspaceStore((s) => s.requestCloseTab);
  const reorderTabs = useWorkspaceStore((s) => s.reorderTabs);
  const splitViewEnabled = useWorkspaceStore((s) => s.splitViewEnabled);
  const toggleSplitView = useWorkspaceStore((s) => s.toggleSplitView);

  const [dragIndex, setDragIndex] = useState<number | null>(null);
  const activeTabRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    activeTabRef.current?.scrollIntoView?.({ inline: "nearest", block: "nearest" });
  }, [activeId, tabs.length]);

  return (
    <div
      className="h-9 bg-sidebar border-b border-border-subtle flex items-center justify-between select-none shrink-0"
      role="tablist"
      aria-label={pane === "primary" ? "Primary Workspace Tabs" : "Secondary Split Tabs"}
    >
      <div className="flex items-center h-full overflow-x-auto min-w-0">
        {tabs.map((tab: WorkspaceTab, idx: number) => {
          const isActive = tab.id === activeId;
          return (
            <div
              key={`${pane}-${tab.id}`}
              ref={isActive ? activeTabRef : undefined}
              draggable={pane === "primary"}
              onDragStart={() => setDragIndex(idx)}
              onDragOver={(e) => {
                if (pane === "primary") e.preventDefault();
              }}
              onDrop={() => {
                if (pane === "primary" && dragIndex !== null) {
                  reorderTabs(dragIndex, idx);
                }
                setDragIndex(null);
              }}
              onDragEnd={() => setDragIndex(null)}
              className={`group flex items-center h-full border-r border-border-subtle transition-colors duration-fast shrink-0 ${
                isActive
                  ? "bg-panel-primary text-fg-primary border-t-2 border-t-accent"
                  : "bg-sidebar text-fg-muted hover:bg-hover/60 hover:text-fg-secondary border-t-2 border-t-transparent"
              }`}
            >
              <button
                type="button"
                role="tab"
                aria-selected={isActive}
                onClick={() => onSelect(tab.id)}
                className="h-full px-3 flex items-center gap-2 text-secondary whitespace-nowrap focus:outline-none"
              >
                <span>{tab.title}</span>
                {tab.dirty && (
                  <span
                    className="h-1.5 w-1.5 rounded-full bg-accent shrink-0"
                    title="Unsaved changes"
                    aria-label="Unsaved changes"
                  />
                )}
              </button>
              {pane === "primary" && tab.closable !== false && (
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    requestCloseTab(tab.id);
                  }}
                  aria-label={`Close ${tab.title}`}
                  className="mr-1.5 p-0.5 text-fg-muted opacity-70 group-hover:opacity-100 hover:bg-hover hover:text-fg-primary transition-opacity duration-fast"
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
          );
        })}
      </div>

      {pane === "primary" && (
        <div className="px-2 flex items-center shrink-0">
          <button
            type="button"
            onClick={toggleSplitView}
            title={splitViewEnabled ? "Close Split View" : "Split Workspace Right"}
            aria-label={splitViewEnabled ? "Close Split View" : "Split Workspace Right"}
            className={`p-1 transition-colors duration-fast ${
              splitViewEnabled
                ? "text-accent bg-accent-muted"
                : "text-fg-muted hover:text-fg-primary hover:bg-hover"
            }`}
          >
            <Columns2 className="h-3.5 w-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
