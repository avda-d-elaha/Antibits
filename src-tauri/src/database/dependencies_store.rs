use crate::database::Database;
use crate::dependencies::types::{
    DependencyActionType, DependencyItemStatus, DependencyRunItem, DependencyRunRecord,
    DependencyRunStatus, IntegrityVerificationStatus,
};
use crate::diagnostics::AppErrorPayload;
use crate::discovery::types::SetupMode;
use chrono::{DateTime, Utc};
use rusqlite::params;

fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn enum_to_str<T: serde::Serialize>(val: &T) -> String {
    serde_json::to_value(val)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| "unknown".to_string())
}

fn enum_from_str<T: serde::de::DeserializeOwned>(raw: &str, default: T) -> T {
    serde_json::from_value(serde_json::Value::String(raw.to_string())).unwrap_or(default)
}

impl Database {
    pub fn save_dependency_run(&self, run: &DependencyRunRecord) -> Result<(), AppErrorPayload> {
        let mut conn = self.conn.lock().map_err(|_| {
            AppErrorPayload::new(
                "DB_LOCK_POISONED",
                "Local database lock failed while saving dependency run.",
                "Mutex poisoned in save_dependency_run.",
                "Restart Antibits.",
                false,
            )
        })?;

        let tx = conn.transaction().map_err(|e| {
            AppErrorPayload::new(
                "DB_TX_FAILED",
                "Failed to begin SQLite transaction for dependency run.",
                e.to_string(),
                "Retry the dependency operation.",
                true,
            )
        })?;

        let req_json =
            serde_json::to_string(&run.requested_tool_ids).unwrap_or_else(|_| "[]".into());
        let mode_str = run.setup_mode.as_ref().map(enum_to_str);

        tx.execute(
            "INSERT INTO dependency_runs (
                run_id, operation_kind, setup_mode, status, requested_tool_ids_json,
                total_download_bytes, total_install_bytes, available_disk_bytes,
                elevation_required, completed_count, failed_count, skipped_count,
                summary_message, created_at, updated_at, completed_at
            ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16)
            ON CONFLICT(run_id) DO UPDATE SET
                status = excluded.status,
                completed_count = excluded.completed_count,
                failed_count = excluded.failed_count,
                skipped_count = excluded.skipped_count,
                summary_message = excluded.summary_message,
                updated_at = excluded.updated_at,
                completed_at = excluded.completed_at",
            params![
                run.run_id,
                run.operation_kind,
                mode_str,
                enum_to_str(&run.status),
                req_json,
                run.total_download_bytes as i64,
                run.total_install_bytes as i64,
                run.available_disk_bytes as i64,
                i64::from(run.elevation_required),
                run.completed_count as i64,
                run.failed_count as i64,
                run.skipped_count as i64,
                run.summary_message,
                run.created_at.to_rfc3339(),
                run.updated_at.to_rfc3339(),
                run.completed_at.map(|d| d.to_rfc3339()),
            ],
        )
        .map_err(|e| {
            AppErrorPayload::new(
                "DB_DEP_RUN_SAVE_FAILED",
                "Failed to persist dependency run record.",
                e.to_string(),
                "Check disk space and retry.",
                true,
            )
        })?;

        tx.execute(
            "DELETE FROM dependency_run_items WHERE run_id = ?1",
            params![run.run_id],
        )
        .map_err(|e| {
            AppErrorPayload::new(
                "DB_DEP_ITEMS_CLEAR_FAILED",
                "Failed to update dependency run items.",
                e.to_string(),
                "Retry the operation.",
                true,
            )
        })?;

        for item in &run.items {
            tx.execute(
                "INSERT INTO dependency_run_items (
                    item_id, run_id, step_index, tool_id, display_name, action_type, status,
                    source_provider, package_id, official_url, expected_sha256, integrity_status,
                    elevation_required, elevation_reason, download_bytes, install_bytes,
                    started_at, finished_at, duration_ms, message, failure_reason,
                    recovery_action, rollback_performed, output_excerpt
                ) VALUES (
                    ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24
                )",
                params![
                    item.item_id,
                    run.run_id,
                    item.step_index as i64,
                    item.tool_id,
                    item.display_name,
                    enum_to_str(&item.action_type),
                    enum_to_str(&item.status),
                    item.source_provider,
                    item.package_id,
                    item.official_url,
                    item.expected_sha256,
                    enum_to_str(&item.integrity_status),
                    i64::from(item.elevation_required),
                    item.elevation_reason,
                    item.download_bytes as i64,
                    item.install_bytes as i64,
                    item.started_at.map(|d| d.to_rfc3339()),
                    item.finished_at.map(|d| d.to_rfc3339()),
                    item.duration_ms.map(|d| d as i64),
                    item.message,
                    item.failure_reason,
                    item.recovery_action,
                    i64::from(item.rollback_performed),
                    item.output_excerpt,
                ],
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "DB_DEP_ITEM_SAVE_FAILED",
                    "Failed to save dependency step record.",
                    e.to_string(),
                    "Retry the operation.",
                    true,
                )
            })?;
        }

        tx.commit().map_err(|e| {
            AppErrorPayload::new(
                "DB_TX_COMMIT_FAILED",
                "Failed to commit dependency run transaction.",
                e.to_string(),
                "Retry the operation.",
                true,
            )
        })
    }

    pub fn list_dependency_runs(
        &self,
        limit: usize,
    ) -> Result<Vec<DependencyRunRecord>, AppErrorPayload> {
        let conn = self.conn.lock().map_err(|_| {
            AppErrorPayload::new(
                "DB_LOCK_POISONED",
                "Local database lock failed while listing dependency runs.",
                "Mutex poisoned in list_dependency_runs.",
                "Restart Antibits.",
                false,
            )
        })?;

        let mut stmt = conn
            .prepare(
                "SELECT run_id, operation_kind, setup_mode, status, requested_tool_ids_json,
                        total_download_bytes, total_install_bytes, available_disk_bytes,
                        elevation_required, completed_count, failed_count, skipped_count,
                        summary_message, created_at, updated_at, completed_at
                 FROM dependency_runs
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "DB_DEP_LIST_FAILED",
                    "Failed to query dependency run history.",
                    e.to_string(),
                    "Retry loading Tool Manager.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![limit.clamp(1, 100) as i64], |r| {
                let run_id: String = r.get(0)?;
                let mode_raw: Option<String> = r.get(2)?;
                let status_raw: String = r.get(3)?;
                let req_json: String = r.get(4)?;
                let created_raw: String = r.get(13)?;
                let updated_raw: String = r.get(14)?;
                let completed_raw: Option<String> = r.get(15)?;
                Ok(DependencyRunRecord {
                    run_id,
                    operation_kind: r.get(1)?,
                    setup_mode: mode_raw.map(|m| enum_from_str(&m, SetupMode::Recommended)),
                    status: enum_from_str(&status_raw, DependencyRunStatus::Failed),
                    requested_tool_ids: serde_json::from_str(&req_json).unwrap_or_default(),
                    total_download_bytes: r.get::<_, i64>(5)?.max(0) as u64,
                    total_install_bytes: r.get::<_, i64>(6)?.max(0) as u64,
                    available_disk_bytes: r.get::<_, i64>(7)?.max(0) as u64,
                    elevation_required: r.get::<_, i64>(8)? != 0,
                    completed_count: r.get::<_, i64>(9)?.max(0) as usize,
                    failed_count: r.get::<_, i64>(10)?.max(0) as usize,
                    skipped_count: r.get::<_, i64>(11)?.max(0) as usize,
                    summary_message: r.get(12)?,
                    created_at: parse_dt(&created_raw),
                    updated_at: parse_dt(&updated_raw),
                    completed_at: completed_raw.as_deref().map(parse_dt),
                    items: Vec::new(),
                })
            })
            .map_err(|e| {
                AppErrorPayload::new(
                    "DB_DEP_LIST_QUERY_FAILED",
                    "Failed to read dependency runs from SQLite.",
                    e.to_string(),
                    "Retry loading Tool Manager.",
                    true,
                )
            })?;

        let mut runs = Vec::new();
        for row in rows.flatten() {
            let mut run = row;
            run.items = load_run_items(&conn, &run.run_id)?;
            runs.push(run);
        }
        Ok(runs)
    }

    pub fn get_dependency_run(
        &self,
        run_id: &str,
    ) -> Result<Option<DependencyRunRecord>, AppErrorPayload> {
        let all = self.list_dependency_runs(100)?;
        Ok(all.into_iter().find(|r| r.run_id == run_id))
    }
}

fn load_run_items(
    conn: &rusqlite::Connection,
    run_id: &str,
) -> Result<Vec<DependencyRunItem>, AppErrorPayload> {
    let mut stmt = conn
        .prepare(
            "SELECT item_id, run_id, step_index, tool_id, display_name, action_type, status,
                    source_provider, package_id, official_url, expected_sha256, integrity_status,
                    elevation_required, elevation_reason, download_bytes, install_bytes,
                    started_at, finished_at, duration_ms, message, failure_reason,
                    recovery_action, rollback_performed, output_excerpt
             FROM dependency_run_items
             WHERE run_id = ?1
             ORDER BY step_index ASC",
        )
        .map_err(|e| {
            AppErrorPayload::new(
                "DB_DEP_ITEMS_QUERY_FAILED",
                "Failed to load dependency step details.",
                e.to_string(),
                "Retry opening run details.",
                true,
            )
        })?;

    let rows = stmt
        .query_map(params![run_id], |r| {
            let action_raw: String = r.get(5)?;
            let status_raw: String = r.get(6)?;
            let integrity_raw: String = r.get(11)?;
            let started_raw: Option<String> = r.get(16)?;
            let finished_raw: Option<String> = r.get(17)?;
            Ok(DependencyRunItem {
                item_id: r.get(0)?,
                run_id: r.get(1)?,
                step_index: r.get::<_, i64>(2)?.max(0) as usize,
                tool_id: r.get(3)?,
                display_name: r.get(4)?,
                action_type: enum_from_str(&action_raw, DependencyActionType::ManualGuidance),
                status: enum_from_str(&status_raw, DependencyItemStatus::Failed),
                source_provider: r.get(7)?,
                package_id: r.get(8)?,
                official_url: r.get(9)?,
                expected_sha256: r.get(10)?,
                integrity_status: enum_from_str(
                    &integrity_raw,
                    IntegrityVerificationStatus::NotApplicable,
                ),
                elevation_required: r.get::<_, i64>(12)? != 0,
                elevation_reason: r.get(13)?,
                download_bytes: r.get::<_, i64>(14)?.max(0) as u64,
                install_bytes: r.get::<_, i64>(15)?.max(0) as u64,
                started_at: started_raw.as_deref().map(parse_dt),
                finished_at: finished_raw.as_deref().map(parse_dt),
                duration_ms: r.get::<_, Option<i64>>(18)?.map(|v| v.max(0) as u64),
                message: r.get(19)?,
                failure_reason: r.get(20)?,
                recovery_action: r.get(21)?,
                rollback_performed: r.get::<_, i64>(22)? != 0,
                output_excerpt: r.get(23)?,
            })
        })
        .map_err(|e| {
            AppErrorPayload::new(
                "DB_DEP_ITEMS_READ_FAILED",
                "Failed to read dependency step rows.",
                e.to_string(),
                "Retry opening run details.",
                true,
            )
        })?;

    Ok(rows.flatten().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn saves_and_reloads_partial_failure_dependency_run() {
        let tmp = std::env::temp_dir().join(format!("antibits_dep_test_{}.db", Uuid::new_v4()));
        let db = Database::open(&tmp).expect("open db");

        let now = Utc::now();
        let run = DependencyRunRecord {
            run_id: "DEP-TEST01".into(),
            operation_kind: "install_plan".into(),
            setup_mode: Some(SetupMode::Custom),
            status: DependencyRunStatus::PartialFailure,
            requested_tool_ids: vec!["mingw-gcc".into(), "mingw-gxx".into()],
            total_download_bytes: 120_000_000,
            total_install_bytes: 190_000_000,
            available_disk_bytes: 80_000_000_000,
            elevation_required: true,
            completed_count: 1,
            failed_count: 1,
            skipped_count: 29,
            summary_message: "Partial completion test".into(),
            created_at: now,
            updated_at: now,
            completed_at: Some(now),
            items: vec![
                DependencyRunItem {
                    item_id: "DEPI-1".into(),
                    run_id: "DEP-TEST01".into(),
                    step_index: 0,
                    tool_id: "mingw-gcc".into(),
                    display_name: "MinGW GCC".into(),
                    action_type: DependencyActionType::InstallWslApt,
                    status: DependencyItemStatus::RequiresElevation,
                    source_provider: "Ubuntu Official APT".into(),
                    package_id: Some("gcc-mingw-w64-x86-64".into()),
                    official_url: Some("http://archive.ubuntu.com/ubuntu".into()),
                    expected_sha256: None,
                    integrity_status: IntegrityVerificationStatus::VerifiedAptGpg,
                    elevation_required: true,
                    elevation_reason: Some("sudo required".into()),
                    download_bytes: 100,
                    install_bytes: 200,
                    started_at: Some(now),
                    finished_at: Some(now),
                    duration_ms: Some(45),
                    message: "Interactive sudo required".into(),
                    failure_reason: Some("sudo -n failed".into()),
                    recovery_action: Some("Run apt-get in WSL".into()),
                    rollback_performed: false,
                    output_excerpt: None,
                },
                DependencyRunItem {
                    item_id: "DEPI-2".into(),
                    run_id: "DEP-TEST01".into(),
                    step_index: 1,
                    tool_id: "mingw-gxx".into(),
                    display_name: "MinGW G++".into(),
                    action_type: DependencyActionType::InstallWslApt,
                    status: DependencyItemStatus::BlockedByDependency,
                    source_provider: "Ubuntu Official APT".into(),
                    package_id: Some("g++-mingw-w64-x86-64".into()),
                    official_url: None,
                    expected_sha256: None,
                    integrity_status: IntegrityVerificationStatus::NotApplicable,
                    elevation_required: true,
                    elevation_reason: None,
                    download_bytes: 0,
                    install_bytes: 0,
                    started_at: Some(now),
                    finished_at: Some(now),
                    duration_ms: Some(0),
                    message: "Blocked by mingw-gcc".into(),
                    failure_reason: Some("Blocked".into()),
                    recovery_action: Some("Resolve mingw-gcc first".into()),
                    rollback_performed: false,
                    output_excerpt: None,
                },
            ],
        };

        db.save_dependency_run(&run).expect("save run");
        let loaded = db
            .get_dependency_run("DEP-TEST01")
            .expect("get run")
            .expect("exists");
        assert_eq!(loaded.status, DependencyRunStatus::PartialFailure);
        assert_eq!(loaded.items.len(), 2);
        assert_eq!(
            loaded.items[0].status,
            DependencyItemStatus::RequiresElevation
        );
        assert_eq!(
            loaded.items[1].status,
            DependencyItemStatus::BlockedByDependency
        );

        let _ = std::fs::remove_file(tmp);
    }
}
