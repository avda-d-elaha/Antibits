pub mod ollama;
pub mod policy;
pub mod types;

pub use ollama::{
    detect_ollama_runtime, fetch_model_details, parse_and_validate_endpoint,
    start_local_ollama_service, stream_ollama_chat, OllamaChatMessage, OllamaStreamOutcome,
};
pub use policy::{
    build_system_prompt, extract_and_validate_proposals, format_user_prompt_with_attachments,
    sanitize_untrusted_text,
};
pub use types::{
    AiActionProposal, AiAttachmentKind, AiContextAttachment, AiConversationDetail,
    AiConversationSummary, AiMessageRecord, AiModelDescriptor, AiModelDetails,
    AiProposalActionType, AiProposalStatus, AiRuntimeStatus, AiSendMessageRequest,
    AiStreamChunkEvent,
};
