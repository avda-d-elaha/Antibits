import type { PillVariant } from "@/components/common/StatusPill";
import type {
  CapabilityStatus,
  HealthState,
  InstallState,
  IntegrationState,
  ToolEnvironmentKey,
} from "@/types/discovery";

export function formatStorageBytes(bytes: number | null | undefined): string {
  if (bytes == null || bytes === 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function formatEnvironmentLabel(env: ToolEnvironmentKey): string {
  switch (env) {
    case "windows_host":
      return "Windows Host";
    case "wsl_ubuntu":
      return "WSL2 Ubuntu";
    case "windows_sandbox":
      return "Windows Sandbox";
    case "host_embedded":
      return "Embedded";
  }
}

export function installBadge(state: InstallState): { label: string; variant: PillVariant } {
  switch (state) {
    case "installed":
      return { label: "Installed", variant: "success" };
    case "missing":
      return { label: "Missing", variant: "warning" };
    case "unscanned":
      return { label: "Unscanned", variant: "neutral" };
  }
}

export function healthBadge(state: HealthState): { label: string; variant: PillVariant } {
  switch (state) {
    case "working":
      return { label: "Working", variant: "success" };
    case "degraded":
      return { label: "Degraded", variant: "warning" };
    case "broken":
      return { label: "Broken", variant: "error" };
    case "unverified":
      return { label: "Unverified", variant: "neutral" };
  }
}

export function integrationBadge(state: IntegrationState): { label: string; variant: PillVariant } {
  switch (state) {
    case "integrated":
      return { label: "Integrated", variant: "success" };
    case "needs_configuration":
      return { label: "Needs Config", variant: "warning" };
    case "not_integrated":
      return { label: "Not Integrated", variant: "info" };
    case "unavailable":
      return { label: "Unavailable", variant: "neutral" };
  }
}

export function capabilityBadge(status: CapabilityStatus): { label: string; variant: PillVariant } {
  switch (status) {
    case "available":
      return { label: "Available", variant: "success" };
    case "pending_bridge":
      return { label: "Ready (Bridge Pending)", variant: "info" };
    case "degraded":
      return { label: "Degraded", variant: "warning" };
    case "unavailable":
      return { label: "Unavailable", variant: "error" };
  }
}
