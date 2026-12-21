use crate::analysis::types::BinarySimilarityReport;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppEntry {
    pub id: String,
    pub hive: String,
    pub registry_key: String,
    pub display_name: String,
    pub display_version: Option<String>,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    pub estimated_size_kb: Option<u64>,
    pub install_date: Option<String>,
    pub uninstall_registered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppPathEntry {
    pub exe_name: String,
    pub executable_path: String,
    pub search_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryFootprintSnapshot {
    pub snapshot_id: String,
    pub label: String,
    pub captured_at: DateTime<Utc>,
    pub total_apps: usize,
    pub total_app_paths: usize,
    pub sha256: String,
    pub apps: Vec<InstalledAppEntry>,
    pub app_paths: Vec<AppPathEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryFootprintSummary {
    pub snapshot_id: String,
    pub label: String,
    pub app_count: usize,
    pub sha256: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifiedAppDiff {
    pub display_name: String,
    pub registry_key: String,
    pub previous_version: Option<String>,
    pub new_version: Option<String>,
    pub previous_location: Option<String>,
    pub new_location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryFootprintDiff {
    pub baseline_id: String,
    pub baseline_label: String,
    pub current_id: String,
    pub current_label: String,
    pub added_apps: Vec<InstalledAppEntry>,
    pub removed_apps: Vec<InstalledAppEntry>,
    pub modified_apps: Vec<ModifiedAppDiff>,
    pub added_app_paths: Vec<AppPathEntry>,
    pub removed_app_paths: Vec<AppPathEntry>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxTraceSummary {
    pub session_id: String,
    pub parsed_from_path: String,
    pub total_events: usize,
    pub processes_observed: Vec<String>,
    pub files_read: Vec<String>,
    pub files_written: Vec<String>,
    pub dlls_loaded: Vec<String>,
    pub registry_keys_read: Vec<String>,
    pub registry_keys_written: Vec<String>,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxTraceSession {
    pub session_id: String,
    pub target_path: String,
    pub target_file_name: String,
    pub wsb_path: String,
    pub output_dir: String,
    pub status: String,
    pub network_disabled: bool,
    pub input_read_only: bool,
    pub procmon_staged: bool,
    pub frida_staged: bool,
    pub sandbox_available: bool,
    pub summary: Option<SandboxTraceSummary>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DifferentialTraceReport {
    pub baseline_session_id: String,
    pub comparison_session_id: String,
    pub new_files_read: Vec<String>,
    pub removed_files_read: Vec<String>,
    pub new_files_written: Vec<String>,
    pub new_dlls_loaded: Vec<String>,
    pub new_registry_read: Vec<String>,
    pub new_registry_written: Vec<String>,
    pub shared_files_count: usize,
    pub shared_registry_count: usize,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoldenTestCase {
    pub id: String,
    pub description: String,
    pub input_args: Vec<String>,
    pub expected_exit_code: i32,
    pub expected_output_contains: Vec<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanRoomSpec {
    pub spec_version: String,
    pub generated_at: DateTime<Utc>,
    pub clean_room_policy_enforced: bool,
    pub original_files_untouched: bool,
    pub target_file_name: String,
    pub original_path: String,
    pub original_sha256: String,
    pub file_size: u64,
    pub binary_format: String,
    pub architecture: String,
    pub subsystem: String,
    pub is_dll: bool,
    pub shannon_entropy: f64,
    pub packing_assessment: String,
    pub mitigation_score: Option<u8>,
    pub imphash_sha256: Option<String>,
    pub exported_symbols: Vec<String>,
    pub imported_dlls: Vec<String>,
    pub observed_files_read: Vec<String>,
    pub observed_files_written: Vec<String>,
    pub observed_registry_keys: Vec<String>,
    pub golden_tests: Vec<GoldenTestCase>,
    pub wall2_ai_prompt_markdown: String,
    pub spec_markdown: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanRoomBuildResult {
    pub build_id: String,
    pub language: String,
    pub compiler_used: String,
    pub success: bool,
    pub duration_ms: u64,
    pub output_binary_path: Option<String>,
    pub output_binary_sha256: Option<String>,
    pub compiler_stdout: String,
    pub compiler_stderr: String,
    pub equivalence_report: Option<BinarySimilarityReport>,
    pub original_sha256_verified_unchanged: bool,
    pub built_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanRoomWorkspaceRecord {
    pub workspace_id: String,
    pub name: String,
    pub original_target_path: String,
    pub original_sha256: String,
    pub workspace_dir: String,
    pub language: String,
    pub spec: CleanRoomSpec,
    pub generated_files: Vec<String>,
    pub last_build: Option<CleanRoomBuildResult>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
