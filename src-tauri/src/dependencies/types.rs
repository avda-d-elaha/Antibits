use crate::discovery::types::SetupMode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrustedSourceProvider {
    Winget,
    WslApt,
    OsFeature,
    ManualOfficial,
    HostEmbedded,
    NeverAutoDownload,
}

impl TrustedSourceProvider {
    pub fn display_label(&self) -> &'static str {
        match self {
            Self::Winget => "Microsoft Winget (Official Catalog)",
            Self::WslApt => "Ubuntu Official APT (GPG-Signed, WSL2)",
            Self::OsFeature => "Windows Built-in Optional Feature",
            Self::ManualOfficial => "Official Distribution / Manual Locate",
            Self::HostEmbedded => "Embedded Host Runtime",
            Self::NeverAutoDownload => "Existing Local Model (Never Auto-Downloaded)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedPackageSpec {
    pub tool_id: String,
    pub provider: TrustedSourceProvider,
    pub provider_label: String,
    pub package_id: Option<String>,
    pub publisher: String,
    pub official_homepage: String,
    pub install_scope: String,
    pub elevation_required: bool,
    pub elevation_reason: Option<String>,
    pub supports_automated_install: bool,
    pub integrity_mechanism: String,
    pub manual_command_hint: Option<String>,
    pub policy_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedSourceMetadata {
    pub resolved_version: Option<String>,
    pub publisher: Option<String>,
    pub installer_url: Option<String>,
    pub installer_sha256: Option<String>,
    pub installer_type: Option<String>,
    pub apt_origin: Option<String>,
    pub source_verified: bool,
    pub wsl_sudo_noninteractive_ready: Option<bool>,
    pub probe_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DependencyActionType {
    ReuseExisting,
    InstallWinget,
    InstallWslApt,
    RepairIntegration,
    RepairOverride,
    ManualGuidance,
    BlockedIncompatible,
    Skip,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DependencyRunStatus {
    Planning,
    AwaitingApproval,
    Running,
    Completed,
    PartialFailure,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DependencyItemStatus {
    Queued,
    PreflightChecking,
    Acquiring,
    VerifyingIntegrity,
    Installing,
    PostVerifying,
    Completed,
    SkippedAlreadyVerified,
    BlockedByDependency,
    RequiresElevation,
    ManualRequired,
    Failed,
    Cancelled,
    RolledBack,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IntegrityVerificationStatus {
    Pending,
    VerifiedManifestSha256,
    VerifiedAuthenticode,
    VerifiedAptGpg,
    NotApplicable,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPlanItem {
    pub step_index: usize,
    pub tool_id: String,
    pub display_name: String,
    pub environment: String,
    pub action: DependencyActionType,
    pub reason: String,
    pub source_provider: String,
    pub package_id: Option<String>,
    pub publisher: String,
    pub official_url: String,
    pub integrity_mechanism: String,
    pub live_metadata: Option<TrustedSourceMetadata>,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub elevation_required: bool,
    pub elevation_reason: Option<String>,
    pub compatible: bool,
    pub incompatibility_reason: Option<String>,
    pub dependencies: Vec<String>,
    pub manual_command_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyPlanPreview {
    pub mode: SetupMode,
    pub generated_at: DateTime<Utc>,
    pub reusable_count: usize,
    pub actionable_install_count: usize,
    pub manual_or_elevation_count: usize,
    pub blocked_count: usize,
    pub total_download_bytes: u64,
    pub total_install_bytes: u64,
    pub available_disk_bytes: u64,
    pub disk_space_sufficient: bool,
    pub elevation_required: bool,
    pub can_execute: bool,
    pub local_only_warning: Option<String>,
    pub warnings: Vec<String>,
    pub items: Vec<DependencyPlanItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyRunItem {
    pub item_id: String,
    pub run_id: String,
    pub step_index: usize,
    pub tool_id: String,
    pub display_name: String,
    pub action_type: DependencyActionType,
    pub status: DependencyItemStatus,
    pub source_provider: String,
    pub package_id: Option<String>,
    pub official_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub integrity_status: IntegrityVerificationStatus,
    pub elevation_required: bool,
    pub elevation_reason: Option<String>,
    pub download_bytes: u64,
    pub install_bytes: u64,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: Option<u64>,
    pub message: String,
    pub failure_reason: Option<String>,
    pub recovery_action: Option<String>,
    pub rollback_performed: bool,
    pub output_excerpt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyRunRecord {
    pub run_id: String,
    pub operation_kind: String,
    pub setup_mode: Option<SetupMode>,
    pub status: DependencyRunStatus,
    pub requested_tool_ids: Vec<String>,
    pub total_download_bytes: u64,
    pub total_install_bytes: u64,
    pub available_disk_bytes: u64,
    pub elevation_required: bool,
    pub completed_count: usize,
    pub failed_count: usize,
    pub skipped_count: usize,
    pub summary_message: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub items: Vec<DependencyRunItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DependencyProgressEvent {
    pub run_id: String,
    pub tool_id: String,
    pub display_name: String,
    pub step_index: usize,
    pub total_steps: usize,
    pub status: DependencyItemStatus,
    pub integrity_status: IntegrityVerificationStatus,
    pub message: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairCheckStep {
    pub name: String,
    pub passed: bool,
    pub status_label: String,
    pub detail: String,
    pub action_taken: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairWorkflowResult {
    pub run_id: String,
    pub tool_id: String,
    pub display_name: String,
    pub overall_status: DependencyRunStatus,
    pub stale_override_cleared: bool,
    pub authenticode_status: Option<String>,
    pub upstream_dependencies_healthy: bool,
    pub checks: Vec<RepairCheckStep>,
    pub recommended_actions: Vec<String>,
    pub summary_message: String,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixPermissionRequest {
    pub tool_id: String,
    pub display_name: String,
    pub action_label: String,
    pub source_provider: String,
    pub package_id: Option<String>,
    pub publisher: String,
    pub official_url: String,
    pub integrity_mechanism: String,
    pub resolved_version: Option<String>,
    pub expected_sha256: Option<String>,
    pub estimated_download_bytes: u64,
    pub elevation_required: bool,
    pub elevation_reason: Option<String>,
    pub command_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OneClickFixResult {
    pub fix_id: String,
    pub tool_id: String,
    pub display_name: String,
    pub fixed: bool,
    pub requires_permission: bool,
    pub permission_request: Option<FixPermissionRequest>,
    pub previous_working: String,
    pub previous_integrated: String,
    pub new_working: String,
    pub new_integrated: String,
    pub actions_taken: Vec<String>,
    pub checks: Vec<RepairCheckStep>,
    pub summary_message: String,
    pub recovery_hint: Option<String>,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFixResult {
    pub attempted_count: usize,
    pub fixed_count: usize,
    pub permission_needed_count: usize,
    pub results: Vec<OneClickFixResult>,
    pub summary_message: String,
}
