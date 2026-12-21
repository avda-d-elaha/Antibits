use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Strictly separated tool lifecycle concepts (Section 07 — never combined into one status).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    Installed,
    Missing,
    Unscanned,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HealthState {
    Working,
    Degraded,
    Broken,
    Unverified,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IntegrationState {
    Integrated,
    NeedsConfiguration,
    NotIntegrated,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolCategory {
    CoreInfrastructure,
    Analysis,
    Development,
    Compilation,
    Diagnostics,
    Testing,
    Virtualization,
    AiModels,
    RuntimeDependencies,
    Utilities,
}

impl ToolCategory {
    pub fn display_label(&self) -> &'static str {
        match self {
            Self::CoreInfrastructure => "Core Infrastructure",
            Self::Analysis => "Analysis",
            Self::Development => "Development",
            Self::Compilation => "Compilation",
            Self::Diagnostics => "Diagnostics",
            Self::Testing => "Testing",
            Self::Virtualization => "Virtualization",
            Self::AiModels => "AI Models",
            Self::RuntimeDependencies => "Runtime Dependencies",
            Self::Utilities => "Utilities",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolEnvironment {
    WindowsHost,
    WslUbuntu,
    WindowsSandbox,
    HostEmbedded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub driver_version: Option<String>,
    pub adapter_ram_mb: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveInfo {
    pub mount_point: String,
    pub free_gb: f64,
    pub total_gb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WslDistroInfo {
    pub name: String,
    pub state: String,
    pub version: u8,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaModelInfo {
    pub name: String,
    pub size_bytes: u64,
    pub family: Option<String>,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaInstallInfo {
    pub detected: bool,
    pub controller_path: Option<String>,
    pub controller_mode: Option<String>,
    pub engine_path: Option<String>,
    pub sandbox_dir: Option<String>,
    pub sandbox_manifest_found: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemProfile {
    pub captured_at: DateTime<Utc>,
    pub os_name: String,
    pub os_version: String,
    pub os_arch: String,
    pub cpu_brand: String,
    pub cpu_physical_cores: usize,
    pub cpu_logical_threads: usize,
    pub gpus: Vec<GpuInfo>,
    pub total_memory_mb: u64,
    pub available_memory_mb: u64,
    pub drives: Vec<DriveInfo>,
    pub wsl_available: bool,
    pub wsl_distros: Vec<WslDistroInfo>,
    pub virtualization_firmware_enabled: Option<bool>,
    pub hypervisor_present: Option<bool>,
    pub windows_sandbox_available: bool,
    pub rea_installation: ReaInstallInfo,
    pub ollama_installed: bool,
    pub ollama_reachable: bool,
    pub ollama_version: Option<String>,
    pub ollama_endpoint: String,
    pub ollama_models: Vec<OllamaModelInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolComponent {
    pub id: String,
    pub display_name: String,
    pub category: ToolCategory,
    pub category_label: String,
    pub description: String,
    pub current_version: Option<String>,
    pub supported_version_range: String,
    pub installation_path: Option<String>,
    pub environment: ToolEnvironment,
    pub installation_source: String,
    pub installed: InstallState,
    pub working: HealthState,
    pub integrated: IntegrationState,
    pub required_capabilities: Vec<String>,
    pub dependencies: Vec<String>,
    pub last_verified_at: Option<DateTime<Utc>>,
    pub failure_info: Option<String>,
    pub estimated_storage_bytes: u64,
    pub measured_storage_bytes: Option<u64>,
    pub essential: bool,
    pub optional: bool,
    pub custom_path_override: Option<String>,
    pub integration_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityStatus {
    Available,
    Degraded,
    PendingBridge,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityMapping {
    pub id: String,
    pub name: String,
    pub description: String,
    pub status: CapabilityStatus,
    pub required_tool_ids: Vec<String>,
    pub missing_tool_ids: Vec<String>,
    pub phase_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveryProgressEvent {
    pub phase: String,
    pub step: usize,
    pub total_steps: usize,
    pub label: String,
    pub detail: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SetupMode {
    Recommended,
    Custom,
    UseExisting,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupPlanItem {
    pub tool_id: String,
    pub display_name: String,
    pub action: String,
    pub reason: String,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub compatible: bool,
    pub incompatibility_reason: Option<String>,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupPlan {
    pub mode: SetupMode,
    pub reusable_count: usize,
    pub missing_essential_count: usize,
    pub selected_install_count: usize,
    pub total_download_bytes: u64,
    pub total_install_bytes: u64,
    pub items: Vec<SetupPlanItem>,
    pub unavailable_features: Vec<String>,
    pub warnings: Vec<String>,
    pub live_installation_phase_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationSummary {
    pub verified_components: Vec<String>,
    pub needs_configuration: Vec<String>,
    pub needs_repair: Vec<String>,
    pub missing_dependencies: Vec<String>,
    pub unavailable_capabilities: Vec<String>,
    pub verification_failures: Vec<String>,
    pub can_enter_workspace: bool,
    pub summary_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingState {
    pub completed: bool,
    pub setup_mode: Option<SetupMode>,
    pub selected_component_ids: Vec<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub has_cached_discovery: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedDiscoveryBundle {
    pub system_profile: Option<SystemProfile>,
    pub tools: Vec<ToolComponent>,
    pub capabilities: Vec<CapabilityMapping>,
    pub verification: Option<VerificationSummary>,
    pub captured_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolDiagnosticReport {
    pub diagnostic_id: String,
    pub generated_at: DateTime<Utc>,
    pub tool: ToolComponent,
    pub dependent_capabilities: Vec<CapabilityMapping>,
    pub recommended_actions: Vec<String>,
}
