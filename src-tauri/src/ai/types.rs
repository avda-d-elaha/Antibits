use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelDescriptor {
    pub name: String,
    pub size_bytes: u64,
    pub family: Option<String>,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
    pub modified_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelDetails {
    pub name: String,
    pub family: Option<String>,
    pub parameter_size: Option<String>,
    pub quantization: Option<String>,
    pub context_length: Option<u32>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiRuntimeStatus {
    pub provider: String,
    pub endpoint: String,
    pub local_only_enforced: bool,
    pub installed: bool,
    pub binary_path: Option<String>,
    pub reachable: bool,
    pub version: Option<String>,
    pub models: Vec<AiModelDescriptor>,
    pub supported_capabilities: Vec<String>,
    pub status_message: String,
    pub checked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiAttachmentKind {
    Project,
    File,
    Report,
    JobError,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiContextAttachment {
    pub id: String,
    pub kind: AiAttachmentKind,
    pub label: String,
    pub source_path: Option<String>,
    pub content: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiProposalActionType {
    SubmitPipelineJob,
    CheckEngineHealth,
    OpenReport,
    VerifyProjectInputs,
}

impl AiProposalActionType {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::SubmitPipelineJob => "submit_pipeline_job",
            Self::CheckEngineHealth => "check_engine_health",
            Self::OpenReport => "open_report",
            Self::VerifyProjectInputs => "verify_project_inputs",
        }
    }

    pub fn from_db_str(raw: &str) -> Option<Self> {
        match raw {
            "submit_pipeline_job" => Some(Self::SubmitPipelineJob),
            "check_engine_health" => Some(Self::CheckEngineHealth),
            "open_report" => Some(Self::OpenReport),
            "verify_project_inputs" => Some(Self::VerifyProjectInputs),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AiProposalStatus {
    Pending,
    Approved,
    Declined,
    Executed,
}

impl AiProposalStatus {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Declined => "declined",
            Self::Executed => "executed",
        }
    }

    pub fn from_db_str(raw: &str) -> Self {
        match raw {
            "approved" => Self::Approved,
            "declined" => Self::Declined,
            "executed" => Self::Executed,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiActionProposal {
    pub proposal_id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub action_type: AiProposalActionType,
    pub title: String,
    pub description: String,
    pub operation_ids: Vec<String>,
    pub target_path: Option<String>,
    pub artifact_id: Option<String>,
    pub status: AiProposalStatus,
    pub result_note: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConversationSummary {
    pub conversation_id: String,
    pub title: String,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub model_name: Option<String>,
    pub context_scope: String,
    pub message_count: usize,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMessageRecord {
    pub message_id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub model_name: Option<String>,
    pub attachments: Vec<AiContextAttachment>,
    pub proposals: Vec<AiActionProposal>,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub total_duration_ms: Option<u64>,
    pub cancelled: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConversationDetail {
    pub summary: AiConversationSummary,
    pub messages: Vec<AiMessageRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiSendMessageRequest {
    pub conversation_id: String,
    pub model_name: String,
    pub prompt: String,
    pub context_scope: String,
    pub project_summary: Option<String>,
    pub attachments: Vec<AiContextAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiStreamChunkEvent {
    pub conversation_id: String,
    pub message_id: String,
    pub delta: String,
    pub done: bool,
    pub cancelled: bool,
    pub prompt_tokens: Option<u64>,
    pub eval_tokens: Option<u64>,
    pub total_duration_ms: Option<u64>,
}
