use crate::engine::types::OperationSelectionMode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStageState {
    Pending,
    WaitingForApproval,
    Queued,
    Running,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Skipped,
    Interrupted,
    Unavailable,
}

impl JobStageState {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::WaitingForApproval => "waiting_for_approval",
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
            Self::Interrupted => "interrupted",
            Self::Unavailable => "unavailable",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "pending" => Self::Pending,
            "waiting_for_approval" => Self::WaitingForApproval,
            "queued" => Self::Queued,
            "running" => Self::Running,
            "paused" => Self::Paused,
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            "skipped" => Self::Skipped,
            "interrupted" => Self::Interrupted,
            "unavailable" => Self::Unavailable,
            _ => Self::Pending,
        }
    }

    pub fn is_active(&self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }

    pub fn is_terminal_recoverable(&self) -> bool {
        matches!(self, Self::Failed | Self::Cancelled | Self::Interrupted)
    }
}

/// Strictly reflects actual engine capabilities — pause is never simulated.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobControlsAvailability {
    pub can_start: bool,
    pub can_approve: bool,
    pub can_pause: bool,
    pub pause_unavailable_reason: Option<String>,
    pub can_resume_checkpoint: bool,
    pub resume_checkpoint_id: Option<String>,
    pub can_stop: bool,
    pub can_retry: bool,
    pub can_open_results: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineStageRecord {
    pub id: String,
    pub job_id: String,
    pub stage_index: usize,
    pub operation_id: String,
    pub stage_name: String,
    pub category: String,
    pub tool_in_use: String,
    pub rea_subcommand: String,
    pub status: JobStageState,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub progress_measurable: bool,
    pub progress_percent: Option<u8>,
    pub message: String,
    pub failure_reason: Option<String>,
    pub recovery_actions: Vec<String>,
    pub generated_artifacts: Vec<String>,
    pub output_json: Option<serde_json::Value>,
    pub raw_stdout: Option<String>,
    pub stderr_excerpt: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PipelineJobRecord {
    pub job_id: String,
    pub correlation_id: String,
    pub dedup_key: String,
    pub title: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub manifest_path: Option<String>,
    pub target_path: Option<String>,
    pub target_input_kind: Option<String>,
    pub mode: OperationSelectionMode,
    pub preset_name: Option<String>,
    pub status: JobStageState,
    pub requires_approval: bool,
    pub approved_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
    pub completed_stages: usize,
    pub total_stages: usize,
    pub failure_reason: Option<String>,
    pub recovery_hint: Option<String>,
    pub resumed_from_checkpoint_id: Option<String>,
    pub saved_report_path: Option<String>,
    pub attach_to_manifest: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub stages: Vec<PipelineStageRecord>,
    pub checkpoints: Vec<JobCheckpointRecord>,
    pub controls: JobControlsAvailability,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLogEntry {
    pub id: i64,
    pub job_id: String,
    pub seq: u64,
    pub stage_index: Option<usize>,
    pub level: String,
    pub category: String,
    pub message: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobLogsPage {
    pub job_id: String,
    pub entries: Vec<JobLogEntry>,
    pub total_count: usize,
    pub offset: usize,
    pub limit: usize,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobCheckpointRecord {
    pub checkpoint_id: String,
    pub job_id: String,
    pub label: String,
    pub stage_index: usize,
    pub completed_operation_ids: Vec<String>,
    pub remaining_operation_ids: Vec<String>,
    pub target_path: Option<String>,
    pub target_sha256: Option<String>,
    pub resumable: bool,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaWorkspaceStageInfo {
    pub stage_key: String,
    pub status: String,
    pub updated_utc: Option<String>,
    pub detail: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReaWorkspaceCheckpoint {
    pub job_id: String,
    pub workspace_path: String,
    pub created_utc: Option<String>,
    pub updated_utc: Option<String>,
    pub stages: Vec<ReaWorkspaceStageInfo>,
    pub verified_via_cli: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckpointsBundle {
    pub antibits_checkpoints: Vec<JobCheckpointRecord>,
    pub rea_workspaces: Vec<ReaWorkspaceCheckpoint>,
    pub wsl_online: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitPipelineJobRequest {
    pub title: Option<String>,
    pub operation_ids: Vec<String>,
    pub mode: OperationSelectionMode,
    pub preset_name: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub manifest_path: Option<String>,
    pub target_path: Option<String>,
    pub target_input_kind: Option<String>,
    pub attach_to_project_manifest: bool,
    pub pre_approved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActiveJobCloseAction {
    CancelAll,
    InterruptAll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareCloseResult {
    pub affected_job_ids: Vec<String>,
    pub checkpoints_saved: usize,
    pub safe_to_close: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawReaJobState {
    pub job_id: String,
    pub created_utc: Option<String>,
    pub updated_utc: Option<String>,
    pub stages: BTreeMap<String, RawReaStageDetail>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RawReaStageDetail {
    pub status: String,
    pub updated_utc: Option<String>,
    #[serde(default)]
    pub detail: serde_json::Value,
}

pub fn compute_job_controls(
    status: &JobStageState,
    checkpoints: &[JobCheckpointRecord],
    has_results: bool,
) -> JobControlsAvailability {
    let resumable_cp = checkpoints
        .iter()
        .find(|cp| cp.resumable && !cp.remaining_operation_ids.is_empty());

    JobControlsAvailability {
        can_start: matches!(status, JobStageState::Pending),
        can_approve: matches!(status, JobStageState::WaitingForApproval),
        // Section 13: Pause and resume must NEVER be simulated when the engine does not support mid-step pause.
        can_pause: false,
        pause_unavailable_reason: Some(
            "Mid-subprocess pause is not supported by REA Autopilot CLI; pause is never simulated."
                .to_string(),
        ),
        can_resume_checkpoint: status.is_terminal_recoverable() && resumable_cp.is_some(),
        resume_checkpoint_id: resumable_cp.map(|c| c.checkpoint_id.clone()),
        can_stop: status.is_active(),
        can_retry: status.is_terminal_recoverable(),
        can_open_results: has_results,
    }
}
