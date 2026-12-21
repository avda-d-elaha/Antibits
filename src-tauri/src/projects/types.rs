use crate::security::ImportInputKind;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const CURRENT_MANIFEST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InputSyncStatus {
    Ok,
    Changed,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInputRef {
    pub id: String,
    pub original_path: String,
    pub normalized_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    pub input_kind: ImportInputKind,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
    pub read_only: bool,
    pub fingerprint_sha256: Option<String>,
    pub modified_at: Option<DateTime<Utc>>,
    pub imported_at: DateTime<Utc>,
    pub status: InputSyncStatus,
    pub warnings: Vec<String>,
    pub exceeds_rea_260_limit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectConfiguration {
    pub selected_environment: String,
    pub notes: String,
    pub preferred_workflow_mode: String,
    pub preserve_original_inputs: bool,
}

impl Default for ProjectConfiguration {
    fn default() -> Self {
        Self {
            selected_environment: "Windows 11 x64 + WSL2 Ubuntu".to_string(),
            notes: String::new(),
            preferred_workflow_mode: "recommended".to_string(),
            preserve_original_inputs: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionHistoryRef {
    pub job_id: String,
    pub operation: String,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactRef {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub path: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRef {
    pub id: String,
    pub title: String,
    pub format: String,
    pub path: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointRef {
    pub id: String,
    pub label: String,
    pub stage: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectManifest {
    pub schema_version: u32,
    pub project_id: String,
    pub project_name: String,
    pub created_at: DateTime<Utc>,
    pub last_opened_at: DateTime<Utc>,
    pub inputs: Vec<ProjectInputRef>,
    pub configuration: ProjectConfiguration,
    pub execution_history: Vec<ExecutionHistoryRef>,
    pub artifacts: Vec<ArtifactRef>,
    pub reports: Vec<ReportRef>,
    pub checkpoints: Vec<CheckpointRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedProject {
    pub manifest: ProjectManifest,
    pub manifest_path: String,
    pub disk_mtime_ms: Option<u64>,
    pub changed_input_count: usize,
    pub missing_input_count: usize,
    pub recommended_workflows: Vec<String>,
    pub recommended_next_action: String,
    pub migrated_from_version: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentProjectRecord {
    pub id: String,
    pub name: String,
    pub manifest_path: String,
    pub input_type: String,
    pub last_opened_at: String,
    pub created_at: String,
    pub manifest_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryTreeEntry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
    pub extension: Option<String>,
    pub read_only: bool,
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryEnumerationResult {
    pub root_path: String,
    pub entries: Vec<DirectoryTreeEntry>,
    pub truncated: bool,
    pub cancelled: bool,
    pub total_visited: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafeTextPreview {
    pub path: String,
    pub file_name: String,
    pub language_hint: String,
    pub content: String,
    pub line_count: usize,
    pub size_bytes: u64,
    pub truncated: bool,
    pub read_only: bool,
}
