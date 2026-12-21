use crate::ai::{
    build_system_prompt, detect_ollama_runtime, extract_and_validate_proposals,
    fetch_model_details, format_user_prompt_with_attachments, start_local_ollama_service,
    stream_ollama_chat, AiActionProposal, AiConversationDetail, AiConversationSummary,
    AiMessageRecord, AiModelDetails, AiProposalStatus, AiRuntimeStatus, AiSendMessageRequest,
    AiStreamChunkEvent, OllamaChatMessage,
};
use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::logging::LogLevel;
use chrono::Utc;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[tauri::command]
pub async fn detect_ai_runtime(
    state: State<'_, AppState>,
) -> Result<AiRuntimeStatus, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let status = tokio::task::spawn_blocking(move || detect_ollama_runtime(&settings))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "AI_DETECT_JOIN_FAILED",
                "Local AI runtime probe task terminated unexpectedly.",
                err.to_string(),
                "Retry detecting the local AI runtime.",
                true,
            )
        })??;

    state.logs.push(
        if status.reachable {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "ai",
        status.status_message.clone(),
        None,
    );
    Ok(status)
}

#[tauri::command]
pub async fn start_local_ollama(
    state: State<'_, AppState>,
) -> Result<AiRuntimeStatus, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let status = tokio::task::spawn_blocking(move || start_local_ollama_service(&settings))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "AI_START_JOIN_FAILED",
                "Local Ollama startup task terminated unexpectedly.",
                err.to_string(),
                "Start Ollama locally and click Refresh Runtime.",
                true,
            )
        })??;

    let _ = state.db.append_audit_chain_event(
        "ai",
        "start_local_ollama",
        &serde_json::json!({
            "endpoint": status.endpoint,
            "reachable": status.reachable,
            "modelsCount": status.models.len(),
        }),
    );

    state.logs.push(
        if status.reachable {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "ai",
        format!("Opt-in local Ollama launch: {}", status.status_message),
        None,
    );
    Ok(status)
}

#[tauri::command]
pub async fn get_ai_model_details(
    model_name: String,
    state: State<'_, AppState>,
) -> Result<AiModelDetails, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    tokio::task::spawn_blocking(move || fetch_model_details(&settings, &model_name))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "AI_SHOW_JOIN_FAILED",
                "Model metadata task terminated unexpectedly.",
                err.to_string(),
                "Retry selecting the model.",
                true,
            )
        })?
}

#[tauri::command]
pub fn list_ai_conversations(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<AiConversationSummary>, AppErrorPayload> {
    state.db.list_ai_conversations(limit.unwrap_or(50))
}

#[tauri::command]
pub fn create_ai_conversation(
    title: Option<String>,
    project_id: Option<String>,
    project_name: Option<String>,
    model_name: Option<String>,
    context_scope: Option<String>,
    state: State<'_, AppState>,
) -> Result<AiConversationSummary, AppErrorPayload> {
    state.db.create_ai_conversation(
        title.as_deref(),
        project_id.as_deref(),
        project_name.as_deref(),
        model_name.as_deref(),
        context_scope.as_deref().unwrap_or("project"),
    )
}

#[tauri::command]
pub fn get_ai_conversation(
    conversation_id: String,
    state: State<'_, AppState>,
) -> Result<Option<AiConversationDetail>, AppErrorPayload> {
    state.db.get_ai_conversation(&conversation_id)
}

#[tauri::command]
pub fn delete_ai_conversation(
    conversation_id: String,
    state: State<'_, AppState>,
) -> Result<(), AppErrorPayload> {
    state.db.delete_ai_conversation(&conversation_id)
}

#[tauri::command]
pub async fn send_ai_message(
    request: AiSendMessageRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AiMessageRecord, AppErrorPayload> {
    let prompt_clean = request.prompt.trim().to_string();
    if prompt_clean.is_empty() {
        return Err(AppErrorPayload::new(
            "AI_PROMPT_EMPTY",
            "Please enter a question or instruction for the local AI assistant.",
            "Empty prompt supplied.",
            "Type a question about your project, report, or error.",
            false,
        ));
    }
    let model_clean = request.model_name.trim().to_string();
    if model_clean.is_empty() || model_clean == "unbound" {
        return Err(AppErrorPayload::new(
            "AI_NO_MODEL_SELECTED",
            "Select an installed local Ollama model before sending a message.",
            "No local model selected.",
            "Start Ollama locally, click Refresh Runtime, and choose an installed model.",
            false,
        ));
    }

    let settings = state.db.load_settings()?;
    let conv_detail = state
        .db
        .get_ai_conversation(&request.conversation_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "AI_CONV_NOT_FOUND",
                "Active AI conversation could not be found.",
                format!("Missing conversation {}", request.conversation_id),
                "Start a new conversation and retry.",
                false,
            )
        })?;

    // Persist user message immediately
    let user_msg_id = format!(
        "MSG-U-{}",
        Uuid::new_v4().simple().to_string()[..8].to_uppercase()
    );
    let user_msg = AiMessageRecord {
        message_id: user_msg_id,
        conversation_id: request.conversation_id.clone(),
        role: "user".to_string(),
        content: prompt_clean.clone(),
        model_name: Some(model_clean.clone()),
        attachments: request.attachments.clone(),
        proposals: Vec::new(),
        prompt_tokens: None,
        eval_tokens: None,
        total_duration_ms: None,
        cancelled: false,
        created_at: Utc::now(),
    };
    state.db.insert_ai_message(&user_msg)?;

    // Auto-title brand new conversation from the user's first prompt
    if conv_detail.summary.message_count == 0 {
        let short_title: String = prompt_clean.chars().take(54).collect();
        let _ = state.db.update_ai_conversation_meta(
            &request.conversation_id,
            Some(&short_title),
            Some(&model_clean),
            Some(&request.context_scope),
        );
    } else {
        let _ = state.db.update_ai_conversation_meta(
            &request.conversation_id,
            None,
            Some(&model_clean),
            Some(&request.context_scope),
        );
    }

    // Build chat history with untrusted-data sandboxing
    let mut chat_messages = Vec::new();
    chat_messages.push(OllamaChatMessage {
        role: "system".to_string(),
        content: build_system_prompt(request.project_summary.as_deref(), &request.context_scope),
    });

    // Include up to last 10 prior turns to stay comfortably within local model context
    let history_slice = if conv_detail.messages.len() > 10 {
        &conv_detail.messages[conv_detail.messages.len() - 10..]
    } else {
        &conv_detail.messages[..]
    };
    for m in history_slice {
        if m.role == "user" || m.role == "assistant" {
            chat_messages.push(OllamaChatMessage {
                role: m.role.clone(),
                content: m.content.clone(),
            });
        }
    }

    let formatted_user_prompt = format_user_prompt_with_attachments(
        &prompt_clean,
        &request.attachments,
        settings.ai.max_context_tokens,
    );
    chat_messages.push(OllamaChatMessage {
        role: "user".to_string(),
        content: formatted_user_prompt,
    });

    let assistant_msg_id = format!(
        "MSG-A-{}",
        Uuid::new_v4().simple().to_string()[..8].to_uppercase()
    );
    let cancel = state.ai_cancel.clone();
    cancel.store(false, Ordering::Relaxed);

    let conv_id_clone = request.conversation_id.clone();
    let msg_id_clone = assistant_msg_id.clone();
    let model_clone = model_clean.clone();
    let app_clone = app.clone();

    let outcome = tokio::task::spawn_blocking(move || {
        stream_ollama_chat(&settings, &model_clone, &chat_messages, &cancel, |delta| {
            let _ = app_clone.emit(
                "ai://stream-chunk",
                &AiStreamChunkEvent {
                    conversation_id: conv_id_clone.clone(),
                    message_id: msg_id_clone.clone(),
                    delta: delta.to_string(),
                    done: false,
                    cancelled: false,
                    prompt_tokens: None,
                    eval_tokens: None,
                    total_duration_ms: None,
                },
            );
        })
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "AI_CHAT_JOIN_FAILED",
            "Local AI streaming task terminated unexpectedly.",
            err.to_string(),
            "Retry sending the prompt.",
            true,
        )
    })??;

    let final_text = if outcome.full_content.trim().is_empty() && outcome.cancelled {
        "[Generation stopped by user before output began.]".to_string()
    } else {
        outcome.full_content
    };

    // Extract & strictly validate any proposed Antibits actions (ZERO shell access!)
    let proposals =
        extract_and_validate_proposals(&final_text, &request.conversation_id, &assistant_msg_id);

    let assistant_record = AiMessageRecord {
        message_id: assistant_msg_id.clone(),
        conversation_id: request.conversation_id.clone(),
        role: "assistant".to_string(),
        content: final_text,
        model_name: Some(model_clean.clone()),
        attachments: Vec::new(),
        proposals,
        prompt_tokens: outcome.prompt_tokens,
        eval_tokens: outcome.eval_tokens,
        total_duration_ms: outcome.total_duration_ms,
        cancelled: outcome.cancelled,
        created_at: Utc::now(),
    };

    state.db.insert_ai_message(&assistant_record)?;

    let _ = app.emit(
        "ai://stream-chunk",
        &AiStreamChunkEvent {
            conversation_id: request.conversation_id,
            message_id: assistant_msg_id,
            delta: String::new(),
            done: true,
            cancelled: outcome.cancelled,
            prompt_tokens: outcome.prompt_tokens,
            eval_tokens: outcome.eval_tokens,
            total_duration_ms: outcome.total_duration_ms,
        },
    );

    state.logs.push(
        if outcome.cancelled {
            LogLevel::Warn
        } else {
            LogLevel::Info
        },
        "ai",
        format!(
            "Local AI ({model_clean}) {} in {} ms (tokens: {} in / {} out, {} validated proposal(s)).",
            if outcome.cancelled { "stopped" } else { "replied" },
            outcome.total_duration_ms.unwrap_or(0),
            outcome.prompt_tokens.unwrap_or(0),
            outcome.eval_tokens.unwrap_or(0),
            assistant_record.proposals.len()
        ),
        None,
    );

    Ok(assistant_record)
}

#[tauri::command]
pub fn stop_ai_generation(state: State<'_, AppState>) -> Result<(), AppErrorPayload> {
    state.ai_cancel.store(true, Ordering::Relaxed);
    state.logs.push(
        LogLevel::Warn,
        "ai",
        "Stop generation requested for active local AI stream.",
        None,
    );
    Ok(())
}

#[tauri::command]
pub fn resolve_ai_action_proposal(
    proposal_id: String,
    status: AiProposalStatus,
    result_note: Option<String>,
    state: State<'_, AppState>,
) -> Result<AiActionProposal, AppErrorPayload> {
    let updated = state.db.resolve_ai_action_proposal(
        &proposal_id,
        status.clone(),
        result_note.as_deref(),
    )?;
    state.logs.push(
        LogLevel::Info,
        "ai",
        format!(
            "AI action proposal {} ({}) marked {:?}.",
            updated.proposal_id, updated.title, status
        ),
        None,
    );
    Ok(updated)
}
