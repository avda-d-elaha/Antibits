use crate::ai::types::{
    AiActionProposal, AiContextAttachment, AiConversationDetail, AiConversationSummary,
    AiMessageRecord, AiProposalActionType, AiProposalStatus,
};
use crate::database::Database;
use crate::diagnostics::AppErrorPayload;
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

impl Database {
    pub fn create_ai_conversation(
        &self,
        title: Option<&str>,
        project_id: Option<&str>,
        project_name: Option<&str>,
        model_name: Option<&str>,
        context_scope: &str,
    ) -> Result<AiConversationSummary, AppErrorPayload> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let conv_id = format!(
            "CONV-{}",
            Uuid::new_v4().simple().to_string()[..10].to_uppercase()
        );
        let clean_title = title
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("New Local Conversation")
            .chars()
            .take(100)
            .collect::<String>();

        let guard = self.lock_conn("create_ai_conversation")?;
        guard
            .execute(
                "INSERT INTO ai_conversations (
                   conversation_id, title, project_id, project_name, model_name,
                   context_scope, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    conv_id,
                    clean_title,
                    project_id,
                    project_name,
                    model_name,
                    context_scope,
                    now_str,
                    now_str,
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_CONV_CREATE_FAILED",
                    "Failed creating local AI conversation in SQLite.",
                    err.to_string(),
                    "Check local disk space and retry.",
                    true,
                )
            })?;

        Ok(AiConversationSummary {
            conversation_id: conv_id,
            title: clean_title,
            project_id: project_id.map(String::from),
            project_name: project_name.map(String::from),
            model_name: model_name.map(String::from),
            context_scope: context_scope.to_string(),
            message_count: 0,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn list_ai_conversations(
        &self,
        limit: usize,
    ) -> Result<Vec<AiConversationSummary>, AppErrorPayload> {
        let guard = self.lock_conn("list_ai_conversations")?;
        let mut stmt = guard
            .prepare(
                "SELECT c.conversation_id, c.title, c.project_id, c.project_name, c.model_name,
                        c.context_scope, c.created_at, c.updated_at,
                        (SELECT COUNT(1) FROM ai_messages m WHERE m.conversation_id = c.conversation_id)
                 FROM ai_conversations c
                 ORDER BY c.updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_CONV_LIST_FAILED",
                    "Could not list saved AI conversations.",
                    err.to_string(),
                    "Retry opening AI Assistant.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![limit.min(100) as i64], |r| {
                let created_str: String = r.get(6)?;
                let updated_str: String = r.get(7)?;
                let msg_cnt: i64 = r.get(8)?;
                Ok(AiConversationSummary {
                    conversation_id: r.get(0)?,
                    title: r.get(1)?,
                    project_id: r.get(2)?,
                    project_name: r.get(3)?,
                    model_name: r.get(4)?,
                    context_scope: r.get(5)?,
                    message_count: msg_cnt.max(0) as usize,
                    created_at: parse_dt(&created_str),
                    updated_at: parse_dt(&updated_str),
                })
            })
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_CONV_ITER_FAILED",
                    "Failed iterating saved AI conversations.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        Ok(rows.flatten().collect())
    }

    pub fn get_ai_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<AiConversationDetail>, AppErrorPayload> {
        let summary_opt = {
            let guard = self.lock_conn("get_ai_conversation_summary")?;
            guard
                .query_row(
                    "SELECT c.conversation_id, c.title, c.project_id, c.project_name, c.model_name,
                            c.context_scope, c.created_at, c.updated_at,
                            (SELECT COUNT(1) FROM ai_messages m WHERE m.conversation_id = c.conversation_id)
                     FROM ai_conversations c
                     WHERE c.conversation_id = ?1",
                    params![conversation_id],
                    |r| {
                        let created_str: String = r.get(6)?;
                        let updated_str: String = r.get(7)?;
                        let msg_cnt: i64 = r.get(8)?;
                        Ok(AiConversationSummary {
                            conversation_id: r.get(0)?,
                            title: r.get(1)?,
                            project_id: r.get(2)?,
                            project_name: r.get(3)?,
                            model_name: r.get(4)?,
                            context_scope: r.get(5)?,
                            message_count: msg_cnt.max(0) as usize,
                            created_at: parse_dt(&created_str),
                            updated_at: parse_dt(&updated_str),
                        })
                    },
                )
                .optional()
                .map_err(|err| {
                    AppErrorPayload::new(
                        "AI_CONV_READ_FAILED",
                        "Failed loading conversation.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?
        };

        let Some(summary) = summary_opt else {
            return Ok(None);
        };

        let proposals = self.list_ai_proposals_for_conversation(conversation_id)?;
        let messages = {
            let guard = self.lock_conn("get_ai_conversation_messages")?;
            let mut stmt = guard
                .prepare(
                    "SELECT message_id, conversation_id, role, content, model_name,
                            attachments_json, prompt_tokens, eval_tokens, total_duration_ms,
                            cancelled, created_at
                     FROM ai_messages
                     WHERE conversation_id = ?1
                     ORDER BY created_at ASC",
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "AI_MSG_LIST_FAILED",
                        "Failed reading conversation messages.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;

            let rows = stmt
                .query_map(params![conversation_id], |r| {
                    let msg_id: String = r.get(0)?;
                    let att_json: String = r.get(5)?;
                    let pt: Option<i64> = r.get(6)?;
                    let et: Option<i64> = r.get(7)?;
                    let dur: Option<i64> = r.get(8)?;
                    let canc: i64 = r.get(9)?;
                    let created_str: String = r.get(10)?;
                    let attachments: Vec<AiContextAttachment> =
                        serde_json::from_str(&att_json).unwrap_or_default();
                    let msg_proposals = proposals
                        .iter()
                        .filter(|p| p.message_id == msg_id)
                        .cloned()
                        .collect();

                    Ok(AiMessageRecord {
                        message_id: msg_id,
                        conversation_id: r.get(1)?,
                        role: r.get(2)?,
                        content: r.get(3)?,
                        model_name: r.get(4)?,
                        attachments,
                        proposals: msg_proposals,
                        prompt_tokens: pt.map(|v| v.max(0) as u64),
                        eval_tokens: et.map(|v| v.max(0) as u64),
                        total_duration_ms: dur.map(|v| v.max(0) as u64),
                        cancelled: canc != 0,
                        created_at: parse_dt(&created_str),
                    })
                })
                .map_err(|err| {
                    AppErrorPayload::new(
                        "AI_MSG_ITER_FAILED",
                        "Failed iterating messages.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;

            rows.flatten().collect::<Vec<_>>()
        };

        Ok(Some(AiConversationDetail { summary, messages }))
    }

    pub fn update_ai_conversation_meta(
        &self,
        conversation_id: &str,
        title: Option<&str>,
        model_name: Option<&str>,
        context_scope: Option<&str>,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("update_ai_conversation_meta")?;
        guard
            .execute(
                "UPDATE ai_conversations
                 SET title = COALESCE(?2, title),
                     model_name = COALESCE(?3, model_name),
                     context_scope = COALESCE(?4, context_scope),
                     updated_at = ?5
                 WHERE conversation_id = ?1",
                params![
                    conversation_id,
                    title,
                    model_name,
                    context_scope,
                    Utc::now().to_rfc3339()
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_CONV_UPDATE_FAILED",
                    "Failed updating conversation metadata.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn delete_ai_conversation(&self, conversation_id: &str) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("delete_ai_conversation")?;
        guard
            .execute(
                "DELETE FROM ai_conversations WHERE conversation_id = ?1",
                params![conversation_id],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_CONV_DELETE_FAILED",
                    "Failed deleting AI conversation.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn insert_ai_message(&self, msg: &AiMessageRecord) -> Result<(), AppErrorPayload> {
        let att_json = serde_json::to_string(&msg.attachments).unwrap_or_else(|_| "[]".into());
        let mut guard = self.lock_conn("insert_ai_message")?;
        let tx = guard.transaction().map_err(|err| {
            AppErrorPayload::new(
                "AI_MSG_TX_FAILED",
                "Failed starting message persistence transaction.",
                err.to_string(),
                "Retry.",
                true,
            )
        })?;

        tx.execute(
            "INSERT INTO ai_messages (
               message_id, conversation_id, role, content, model_name,
               attachments_json, prompt_tokens, eval_tokens, total_duration_ms,
               cancelled, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                msg.message_id,
                msg.conversation_id,
                msg.role,
                msg.content,
                msg.model_name,
                att_json,
                msg.prompt_tokens.map(|v| v as i64),
                msg.eval_tokens.map(|v| v as i64),
                msg.total_duration_ms.map(|v| v as i64),
                if msg.cancelled { 1 } else { 0 },
                msg.created_at.to_rfc3339(),
            ],
        )
        .map_err(|err| {
            AppErrorPayload::new(
                "AI_MSG_INSERT_FAILED",
                "Failed persisting AI message to SQLite.",
                err.to_string(),
                "Check local disk space.",
                true,
            )
        })?;

        for p in &msg.proposals {
            tx.execute(
                "INSERT INTO ai_action_proposals (
                   proposal_id, conversation_id, message_id, action_type, title, description,
                   operation_ids_json, target_path, artifact_id, status, result_note,
                   created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    p.proposal_id,
                    p.conversation_id,
                    p.message_id,
                    p.action_type.as_db_str(),
                    p.title,
                    p.description,
                    serde_json::to_string(&p.operation_ids).unwrap_or_else(|_| "[]".into()),
                    p.target_path,
                    p.artifact_id,
                    p.status.as_db_str(),
                    p.result_note,
                    p.created_at.to_rfc3339(),
                    p.updated_at.to_rfc3339(),
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_PROPOSAL_INSERT_FAILED",
                    "Failed persisting validated AI action proposal.",
                    err.to_string(),
                    "Check local storage.",
                    true,
                )
            })?;
        }

        tx.execute(
            "UPDATE ai_conversations SET updated_at = ?2 WHERE conversation_id = ?1",
            params![msg.conversation_id, Utc::now().to_rfc3339()],
        )
        .map_err(|err| {
            AppErrorPayload::new(
                "AI_CONV_TOUCH_FAILED",
                "Failed updating conversation timestamp.",
                err.to_string(),
                "Retry.",
                true,
            )
        })?;

        tx.commit().map_err(|err| {
            AppErrorPayload::new(
                "AI_MSG_COMMIT_FAILED",
                "Failed committing AI message transaction.",
                err.to_string(),
                "Retry.",
                true,
            )
        })?;
        Ok(())
    }

    pub fn resolve_ai_action_proposal(
        &self,
        proposal_id: &str,
        status: AiProposalStatus,
        result_note: Option<&str>,
    ) -> Result<AiActionProposal, AppErrorPayload> {
        let now_str = Utc::now().to_rfc3339();
        {
            let guard = self.lock_conn("resolve_ai_action_proposal")?;
            let changed = guard
                .execute(
                    "UPDATE ai_action_proposals
                     SET status = ?2, result_note = ?3, updated_at = ?4
                     WHERE proposal_id = ?1",
                    params![proposal_id, status.as_db_str(), result_note, now_str],
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "AI_PROPOSAL_UPDATE_FAILED",
                        "Failed updating AI action proposal decision.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;
            if changed == 0 {
                return Err(AppErrorPayload::new(
                    "AI_PROPOSAL_NOT_FOUND",
                    "Requested AI action proposal could not be found.",
                    format!("No proposal_id={proposal_id}"),
                    "Reload the conversation and retry.",
                    false,
                ));
            }
        }

        let guard = self.lock_conn("get_ai_action_proposal")?;
        guard
            .query_row(
                "SELECT proposal_id, conversation_id, message_id, action_type, title, description,
                        operation_ids_json, target_path, artifact_id, status, result_note,
                        created_at, updated_at
                 FROM ai_action_proposals WHERE proposal_id = ?1",
                params![proposal_id],
                Self::map_proposal_row,
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_PROPOSAL_READ_FAILED",
                    "Failed loading updated proposal.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })
    }

    fn list_ai_proposals_for_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<AiActionProposal>, AppErrorPayload> {
        let guard = self.lock_conn("list_ai_proposals_for_conversation")?;
        let mut stmt = guard
            .prepare(
                "SELECT proposal_id, conversation_id, message_id, action_type, title, description,
                        operation_ids_json, target_path, artifact_id, status, result_note,
                        created_at, updated_at
                 FROM ai_action_proposals
                 WHERE conversation_id = ?1
                 ORDER BY created_at ASC",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_PROPOSAL_LIST_FAILED",
                    "Failed querying action proposals.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![conversation_id], Self::map_proposal_row)
            .map_err(|err| {
                AppErrorPayload::new(
                    "AI_PROPOSAL_ITER_FAILED",
                    "Failed iterating proposals.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;
        Ok(rows.flatten().collect())
    }

    fn map_proposal_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AiActionProposal> {
        let action_str: String = r.get(3)?;
        let ops_json: String = r.get(6)?;
        let status_str: String = r.get(9)?;
        let created_str: String = r.get(11)?;
        let updated_str: String = r.get(12)?;
        Ok(AiActionProposal {
            proposal_id: r.get(0)?,
            conversation_id: r.get(1)?,
            message_id: r.get(2)?,
            action_type: AiProposalActionType::from_db_str(&action_str)
                .unwrap_or(AiProposalActionType::CheckEngineHealth),
            title: r.get(4)?,
            description: r.get(5)?,
            operation_ids: serde_json::from_str(&ops_json).unwrap_or_default(),
            target_path: r.get(7)?,
            artifact_id: r.get(8)?,
            status: AiProposalStatus::from_db_str(&status_str),
            result_note: r.get(10)?,
            created_at: parse_dt(&created_str),
            updated_at: parse_dt(&updated_str),
        })
    }
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn ai_conversations_messages_and_proposals_round_trip() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("phase6_ai.db")).unwrap();

        let conv = db
            .create_ai_conversation(
                Some("Original DLL Audit"),
                Some("proj-1"),
                Some("SampleDll"),
                Some("qwen2.5:3b"),
                "reports",
            )
            .unwrap();
        assert_eq!(conv.title, "Original DLL Audit");

        let now = Utc::now();
        let proposal = AiActionProposal {
            proposal_id: "PROP-TEST01".into(),
            conversation_id: conv.conversation_id.clone(),
            message_id: "MSG-A1".into(),
            action_type: AiProposalActionType::SubmitPipelineJob,
            title: "Run PE Read-Only Check".into(),
            description: "Classify PE exports safely.".into(),
            operation_ids: vec!["rea_classify".into()],
            target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
            artifact_id: None,
            status: AiProposalStatus::Pending,
            result_note: None,
            created_at: now,
            updated_at: now,
        };

        let msg = AiMessageRecord {
            message_id: "MSG-A1".into(),
            conversation_id: conv.conversation_id.clone(),
            role: "assistant".into(),
            content: "Recommended read-only classification.".into(),
            model_name: Some("qwen2.5:3b".into()),
            attachments: Vec::new(),
            proposals: vec![proposal],
            prompt_tokens: Some(120),
            eval_tokens: Some(45),
            total_duration_ms: Some(910),
            cancelled: false,
            created_at: now,
        };
        db.insert_ai_message(&msg).unwrap();

        let detail = db
            .get_ai_conversation(&conv.conversation_id)
            .unwrap()
            .unwrap();
        assert_eq!(detail.summary.message_count, 1);
        assert_eq!(detail.messages[0].proposals.len(), 1);
        assert_eq!(detail.messages[0].prompt_tokens, Some(120));

        let updated_prop = db
            .resolve_ai_action_proposal(
                "PROP-TEST01",
                AiProposalStatus::Approved,
                Some("Submitted to pipeline"),
            )
            .unwrap();
        assert_eq!(updated_prop.status, AiProposalStatus::Approved);

        db.delete_ai_conversation(&conv.conversation_id).unwrap();
        assert!(db
            .get_ai_conversation(&conv.conversation_id)
            .unwrap()
            .is_none());
    }
}
