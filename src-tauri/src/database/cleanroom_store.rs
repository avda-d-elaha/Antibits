use crate::cleanroom::types::{
    CleanRoomWorkspaceRecord, RegistryFootprintSnapshot, RegistryFootprintSummary,
    SandboxTraceSession,
};
use crate::database::Database;
use crate::diagnostics::AppErrorPayload;
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};

impl Database {
    pub fn save_registry_snapshot(
        &self,
        snap: &RegistryFootprintSnapshot,
    ) -> Result<(), AppErrorPayload> {
        let payload_json = serde_json::to_string(snap).map_err(|e| {
            AppErrorPayload::new(
                "REG_SNAP_SERIALIZE",
                "Failed serializing registry snapshot.",
                e.to_string(),
                "Retry scanning installed applications.",
                true,
            )
        })?;
        let guard = self.lock_conn("save_registry_snapshot")?;
        guard
            .execute(
                "INSERT INTO registry_footprint_snapshots (snapshot_id, label, app_count, sha256, payload_json, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(snapshot_id) DO UPDATE SET
                   label = excluded.label,
                   app_count = excluded.app_count,
                   sha256 = excluded.sha256,
                   payload_json = excluded.payload_json",
                params![
                    snap.snapshot_id,
                    snap.label,
                    snap.total_apps as i64,
                    snap.sha256,
                    payload_json,
                    snap.captured_at.to_rfc3339(),
                ],
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "REG_SNAP_WRITE",
                    "Failed saving registry footprint snapshot to SQLite.",
                    e.to_string(),
                    "Verify disk space and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn list_registry_snapshots(
        &self,
        limit: usize,
    ) -> Result<Vec<RegistryFootprintSummary>, AppErrorPayload> {
        let guard = self.lock_conn("list_registry_snapshots")?;
        let mut stmt = guard
            .prepare(
                "SELECT snapshot_id, label, app_count, sha256, created_at
                 FROM registry_footprint_snapshots
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "REG_SNAP_LIST",
                    "Failed reading registry footprint snapshots.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        let rows = stmt
            .query_map(params![limit.min(50) as i64], |r| {
                let ts: String = r.get(4)?;
                let created_at = DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now());
                Ok(RegistryFootprintSummary {
                    snapshot_id: r.get(0)?,
                    label: r.get(1)?,
                    app_count: r.get::<_, i64>(2)?.max(0) as usize,
                    sha256: r.get(3)?,
                    created_at,
                })
            })
            .map_err(|e| {
                AppErrorPayload::new(
                    "REG_SNAP_ITER",
                    "Failed iterating registry snapshots.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(rows.flatten().collect())
    }

    pub fn get_registry_snapshot(
        &self,
        snapshot_id: &str,
    ) -> Result<Option<RegistryFootprintSnapshot>, AppErrorPayload> {
        let guard = self.lock_conn("get_registry_snapshot")?;
        let raw: Option<String> = guard
            .query_row(
                "SELECT payload_json FROM registry_footprint_snapshots WHERE snapshot_id = ?1",
                params![snapshot_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                AppErrorPayload::new(
                    "REG_SNAP_GET",
                    "Failed loading registry footprint snapshot.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        match raw {
            Some(j) => Ok(serde_json::from_str(&j).ok()),
            None => Ok(None),
        }
    }

    pub fn save_sandbox_trace_session(
        &self,
        session: &SandboxTraceSession,
    ) -> Result<(), AppErrorPayload> {
        let payload_json = serde_json::to_string(session).map_err(|e| {
            AppErrorPayload::new(
                "TRACE_SAVE_SERIALIZE",
                "Failed serializing sandbox trace session.",
                e.to_string(),
                "Retry operation.",
                true,
            )
        })?;
        let guard = self.lock_conn("save_sandbox_trace_session")?;
        guard
            .execute(
                "INSERT INTO sandbox_trace_sessions (session_id, target_path, target_file_name, wsb_path, output_dir, status, summary_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(session_id) DO UPDATE SET
                   status = excluded.status,
                   summary_json = excluded.summary_json,
                   updated_at = excluded.updated_at",
                params![
                    session.session_id,
                    session.target_path,
                    session.target_file_name,
                    session.wsb_path,
                    session.output_dir,
                    session.status,
                    payload_json,
                    session.created_at.to_rfc3339(),
                    session.updated_at.to_rfc3339(),
                ],
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "TRACE_SAVE_WRITE",
                    "Failed saving sandbox trace session.",
                    e.to_string(),
                    "Check disk permissions and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn list_sandbox_trace_sessions(
        &self,
        limit: usize,
    ) -> Result<Vec<SandboxTraceSession>, AppErrorPayload> {
        let guard = self.lock_conn("list_sandbox_trace_sessions")?;
        let mut stmt = guard
            .prepare(
                "SELECT summary_json FROM sandbox_trace_sessions
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "TRACE_LIST_QUERY",
                    "Failed reading sandbox trace sessions.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        let rows = stmt
            .query_map(params![limit.min(50) as i64], |r| r.get::<_, String>(0))
            .map_err(|e| {
                AppErrorPayload::new(
                    "TRACE_LIST_ITER",
                    "Failed iterating sandbox trace sessions.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(rows
            .flatten()
            .filter_map(|s| serde_json::from_str::<SandboxTraceSession>(&s).ok())
            .collect())
    }

    pub fn get_sandbox_trace_session(
        &self,
        session_id: &str,
    ) -> Result<Option<SandboxTraceSession>, AppErrorPayload> {
        let guard = self.lock_conn("get_sandbox_trace_session")?;
        let raw: Option<String> = guard
            .query_row(
                "SELECT summary_json FROM sandbox_trace_sessions WHERE session_id = ?1",
                params![session_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                AppErrorPayload::new(
                    "TRACE_GET_QUERY",
                    "Failed loading sandbox trace session.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        match raw {
            Some(j) => Ok(serde_json::from_str(&j).ok()),
            None => Ok(None),
        }
    }

    pub fn save_cleanroom_workspace(
        &self,
        ws: &CleanRoomWorkspaceRecord,
    ) -> Result<(), AppErrorPayload> {
        let spec_json = serde_json::to_string(ws).map_err(|e| {
            AppErrorPayload::new(
                "CLN_SAVE_SERIALIZE",
                "Failed serializing clean-room workspace.",
                e.to_string(),
                "Retry operation.",
                true,
            )
        })?;
        let last_build_json = ws
            .last_build
            .as_ref()
            .and_then(|b| serde_json::to_string(b).ok());
        let guard = self.lock_conn("save_cleanroom_workspace")?;
        guard
            .execute(
                "INSERT INTO cleanroom_workspaces (workspace_id, name, original_target_path, original_sha256, workspace_dir, language, spec_json, last_build_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(workspace_id) DO UPDATE SET
                   spec_json = excluded.spec_json,
                   last_build_json = excluded.last_build_json,
                   updated_at = excluded.updated_at",
                params![
                    ws.workspace_id,
                    ws.name,
                    ws.original_target_path,
                    ws.original_sha256,
                    ws.workspace_dir,
                    ws.language,
                    spec_json,
                    last_build_json,
                    ws.created_at.to_rfc3339(),
                    ws.updated_at.to_rfc3339(),
                ],
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "CLN_SAVE_WRITE",
                    "Failed saving clean-room workspace.",
                    e.to_string(),
                    "Check disk permissions and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn list_cleanroom_workspaces(
        &self,
        limit: usize,
    ) -> Result<Vec<CleanRoomWorkspaceRecord>, AppErrorPayload> {
        let guard = self.lock_conn("list_cleanroom_workspaces")?;
        let mut stmt = guard
            .prepare(
                "SELECT spec_json FROM cleanroom_workspaces
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "CLN_LIST_QUERY",
                    "Failed reading clean-room workspaces.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        let rows = stmt
            .query_map(params![limit.min(50) as i64], |r| r.get::<_, String>(0))
            .map_err(|e| {
                AppErrorPayload::new(
                    "CLN_LIST_ITER",
                    "Failed iterating clean-room workspaces.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(rows
            .flatten()
            .filter_map(|s| serde_json::from_str::<CleanRoomWorkspaceRecord>(&s).ok())
            .collect())
    }

    pub fn get_cleanroom_workspace(
        &self,
        workspace_id: &str,
    ) -> Result<Option<CleanRoomWorkspaceRecord>, AppErrorPayload> {
        let guard = self.lock_conn("get_cleanroom_workspace")?;
        let raw: Option<String> = guard
            .query_row(
                "SELECT spec_json FROM cleanroom_workspaces WHERE workspace_id = ?1",
                params![workspace_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                AppErrorPayload::new(
                    "CLN_GET_QUERY",
                    "Failed loading clean-room workspace.",
                    e.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        match raw {
            Some(j) => Ok(serde_json::from_str(&j).ok()),
            None => Ok(None),
        }
    }
}
