use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ENGINE_BRIDGE_PROTOCOL_VERSION: &str = "1.3.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineConnectionState {
    OfflinePhase1,
    Disconnected,
    ConnectedReadOnly,
    ConnectedControlled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatusSnapshot {
    pub state: EngineConnectionState,
    pub engine_name: String,
    pub engine_version: Option<String>,
    pub bridge_protocol_version: String,
    pub live_execution_enabled: bool,
    pub offline_mode_available: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaControllerStatus {
    pub service: String,
    pub mode: String,
    pub execution_allowed: bool,
    pub approval_issuance_enabled: bool,
    pub binary_execution_enabled: bool,
    pub deployment_stage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaAdapterHealth {
    pub id: String,
    pub tool: String,
    pub available: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub capabilities: Vec<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaToolchainsSnapshot {
    pub wsl: BTreeMap<String, bool>,
    pub python_modules: BTreeMap<String, bool>,
    pub windows_host: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineHealthReport {
    pub status: EngineStatusSnapshot,
    pub checked_at: DateTime<Utc>,
    pub latency_ms: u64,
    pub correlation_id: String,
    pub wsl_distro: String,
    pub offline_forced_by_setting: bool,
    pub resolved_controller_path: String,
    pub resolved_engine_path: Option<String>,
    pub resolved_autopilot_root: Option<String>,
    pub controller: Option<ReaControllerStatus>,
    pub adapters: Vec<ReaAdapterHealth>,
    pub toolchains: Option<ReaToolchainsSnapshot>,
    pub privilege_boundary_notes: Vec<String>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityExecutionMode {
    ReadOnly,
    GatedPhase5,
    Unavailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineCapabilityDescriptor {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub rea_subcommand: String,
    pub execution_mode: CapabilityExecutionMode,
    pub supported_in_phase4: bool,
    pub available_now: bool,
    pub unavailable_reason: Option<String>,
    pub requires_target: bool,
    pub supported_input_kinds: Vec<String>,
    pub required_tools: Vec<String>,
    pub available_tools: Vec<String>,
    pub missing_tools: Vec<String>,
    pub expected_outputs: Vec<String>,
    pub required_permissions: Vec<String>,
    pub isolation_requirements: Vec<String>,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedEngineStateBundle {
    pub health: Option<EngineHealthReport>,
    pub capabilities: Vec<EngineCapabilityDescriptor>,
    pub captured_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OperationSelectionMode {
    Recommended,
    Custom,
    Preset,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub operation_ids: Vec<String>,
    pub built_in: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedOperationStep {
    pub operation_id: String,
    pub name: String,
    pub category: String,
    pub rea_subcommand: String,
    pub execution_mode: CapabilityExecutionMode,
    pub requires_target: bool,
    pub expected_outputs: Vec<String>,
    pub required_tools: Vec<String>,
    pub dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectedOperationItem {
    pub operation_id: String,
    pub name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPlanRequest {
    pub mode: OperationSelectionMode,
    pub custom_operation_ids: Vec<String>,
    pub preset_id: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub target_path: Option<String>,
    pub target_input_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationPlan {
    pub plan_id: String,
    pub generated_at: DateTime<Utc>,
    pub mode: OperationSelectionMode,
    pub preset_name: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub target_path: Option<String>,
    pub target_wsl_path: Option<String>,
    pub target_input_kind: Option<String>,
    pub selected_operations: Vec<PlannedOperationStep>,
    pub rejected_operations: Vec<RejectedOperationItem>,
    pub required_tools: Vec<String>,
    pub available_tools: Vec<String>,
    pub missing_dependencies: Vec<String>,
    pub expected_outputs: Vec<String>,
    pub required_permissions: Vec<String>,
    pub isolation_requirements: Vec<String>,
    pub execution_dependencies: Vec<String>,
    pub estimated_resource_usage: String,
    pub can_execute_now: bool,
    pub blocking_reasons: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteReadOnlyRequest {
    pub operation_ids: Vec<String>,
    pub mode: OperationSelectionMode,
    pub preset_name: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub target_path: Option<String>,
    pub target_input_kind: Option<String>,
    pub attach_to_project_manifest: bool,
    pub manifest_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EngineStepStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStepResult {
    pub step_index: usize,
    pub operation_id: String,
    pub operation_name: String,
    pub rea_subcommand: String,
    pub status: EngineStepStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub summary: String,
    pub output_json: Option<serde_json::Value>,
    pub raw_stdout: Option<String>,
    pub stderr_excerpt: Option<String>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineRunRecord {
    pub run_id: String,
    pub correlation_id: String,
    pub dedup_key: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub target_path: Option<String>,
    pub mode: OperationSelectionMode,
    pub preset_name: Option<String>,
    pub status: EngineStepStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
    pub steps: Vec<EngineStepResult>,
    pub summary: String,
    pub error_message: Option<String>,
    pub saved_report_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineRunEvent {
    pub seq: u64,
    pub event_id: String,
    pub run_id: String,
    pub correlation_id: String,
    pub operation_id: Option<String>,
    pub operation_name: Option<String>,
    pub status: EngineStepStatus,
    pub message: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReaArtifactSource {
    WindowsSandbox,
    WslRea,
    AntibitsRun,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaArtifactSummary {
    pub id: String,
    pub title: String,
    pub category: String,
    pub source: ReaArtifactSource,
    pub format: String,
    pub display_path: String,
    pub relative_group: String,
    pub size_bytes: u64,
    pub modified_at: Option<String>,
    pub readable_offline: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaArtifactListResponse {
    pub artifacts: Vec<ReaArtifactSummary>,
    pub wsl_online: bool,
    pub scanned_roots: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaArtifactContent {
    pub id: String,
    pub title: String,
    pub source: ReaArtifactSource,
    pub format: String,
    pub display_path: String,
    pub size_bytes: u64,
    pub modified_at: Option<String>,
    pub content: String,
    pub truncated: bool,
    pub read_only: bool,
    pub untrusted_data_notice: String,
    pub highlights: Vec<(String, String)>,
}
