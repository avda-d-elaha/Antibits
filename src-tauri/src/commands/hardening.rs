use crate::commands::AppState;
use crate::database::audit_chain::AuditChainVerification;
use crate::database::CURRENT_SCHEMA_VERSION;
use crate::diagnostics::AppErrorPayload;
use crate::logging::{redact_sensitive, LogLevel};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use tauri::State;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreSecurityStatus {
    pub schema_version: i64,
    pub db_integrity_ok: bool,
    pub db_integrity_detail: String,
    pub single_instance_primary: bool,
    pub dpapi_vault_available: bool,
    pub panic_hook_active: bool,
    pub audit_chain_valid: bool,
    pub audit_chain_entries: usize,
    pub audit_chain_head_hash: String,
    pub logs_dir: String,
    pub crash_log_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionCleanupResult {
    pub scanned_files: usize,
    pub deleted_files: usize,
    pub reclaimed_bytes: u64,
    pub retention_days: u32,
    pub target_dirs: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportDiagnosticsExportResult {
    pub output_path: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub included_sections: Vec<String>,
}

#[tauri::command]
pub fn get_core_security_status(
    state: State<'_, AppState>,
) -> Result<CoreSecurityStatus, AppErrorPayload> {
    let audit = state.db.verify_audit_chain()?;
    let (db_ok, db_detail) = state
        .db
        .check_integrity()
        .unwrap_or((state.db_integrity_ok, state.db_integrity_message.clone()));

    let logs_dir = state.data_dir.join("logs");
    let crash_log_count = std::fs::read_dir(&logs_dir)
        .ok()
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("crash_"))
                .count()
        })
        .unwrap_or(0);

    Ok(CoreSecurityStatus {
        schema_version: CURRENT_SCHEMA_VERSION,
        db_integrity_ok: db_ok,
        db_integrity_detail: db_detail,
        single_instance_primary: !state.instance_guard.is_secondary_instance(),
        dpapi_vault_available: cfg!(target_os = "windows"),
        panic_hook_active: true,
        audit_chain_valid: audit.valid,
        audit_chain_entries: audit.total_entries,
        audit_chain_head_hash: audit.head_hash,
        logs_dir: logs_dir.to_string_lossy().to_string(),
        crash_log_count,
    })
}

#[tauri::command]
pub fn verify_audit_chain(
    state: State<'_, AppState>,
) -> Result<AuditChainVerification, AppErrorPayload> {
    let res = state.db.verify_audit_chain()?;
    state.logs.push(
        if res.valid {
            LogLevel::Info
        } else {
            LogLevel::Error
        },
        "security",
        format!(
            "Audit hash chain verification: {} ({} entries, head {}...).",
            if res.valid {
                "VALID"
            } else {
                "TAMPER DETECTED"
            },
            res.total_entries,
            &res.head_hash[..res.head_hash.len().min(12)]
        ),
        None,
    );
    Ok(res)
}

/// Safely removes expired temporary/staging files inside Antibits-managed directories strictly
/// respecting `settings.workspace.retention_days`. Never touches user projects or imported inputs.
#[tauri::command]
pub fn run_retention_cleanup(
    state: State<'_, AppState>,
) -> Result<RetentionCleanupResult, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let retention_days = settings.workspace.retention_days;
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(u64::from(retention_days) * 86_400))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut targets = vec![state.data_dir.join("staging"), state.data_dir.join("logs")];
    let custom_temp = settings.workspace.temp_root.trim();
    if !custom_temp.is_empty() {
        let candidate = PathBuf::from(custom_temp);
        // Safety guard: only sweep custom temp folder if explicitly named under Antibits
        if candidate.is_absolute()
            && candidate.is_dir()
            && candidate
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("antibits")
        {
            targets.push(candidate);
        }
    }

    let mut scanned_files = 0usize;
    let mut deleted_files = 0usize;
    let mut reclaimed_bytes = 0u64;
    let mut cleaned_dirs = Vec::new();

    for dir in &targets {
        if !dir.is_dir() {
            continue;
        }
        cleaned_dirs.push(dir.to_string_lossy().to_string());
        sweep_expired_files(
            dir,
            cutoff,
            0,
            &mut scanned_files,
            &mut deleted_files,
            &mut reclaimed_bytes,
        );
    }

    let message = if deleted_files == 0 {
        format!(
            "Scanned {scanned_files} managed temporary file(s) across {} directory(ies); none exceeded the {retention_days}-day retention window.",
            cleaned_dirs.len()
        )
    } else {
        format!(
            "Cleaned {deleted_files} expired temporary file(s) (reclaimed {reclaimed_bytes} bytes; policy: {retention_days} days). User projects untouched."
        )
    };

    let _ = state.db.append_audit_chain_event(
        "maintenance",
        "retention_cleanup",
        &serde_json::json!({
            "retentionDays": retention_days,
            "scannedFiles": scanned_files,
            "deletedFiles": deleted_files,
            "reclaimedBytes": reclaimed_bytes,
        }),
    );

    state
        .logs
        .push(LogLevel::Info, "maintenance", message.clone(), None);

    Ok(RetentionCleanupResult {
        scanned_files,
        deleted_files,
        reclaimed_bytes,
        retention_days,
        target_dirs: cleaned_dirs,
        message,
    })
}

fn sweep_expired_files(
    dir: &Path,
    cutoff: SystemTime,
    depth: usize,
    scanned: &mut usize,
    deleted: &mut usize,
    reclaimed: &mut u64,
) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sweep_expired_files(&path, cutoff, depth + 1, scanned, deleted, reclaimed);
        } else if path.is_file() {
            *scanned += 1;
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified < cutoff {
                        let size = meta.len();
                        if std::fs::remove_file(&path).is_ok() {
                            *deleted += 1;
                            *reclaimed = reclaimed.saturating_add(size);
                        }
                    }
                }
            }
        }
    }
}

/// Exports a redacted, self-contained JSON support & diagnostics bundle with SHA-256 checksum.
#[tauri::command]
pub fn export_support_diagnostics(
    output_path: Option<String>,
    state: State<'_, AppState>,
) -> Result<SupportDiagnosticsExportResult, AppErrorPayload> {
    let export_path = match output_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => {
            let p = PathBuf::from(raw);
            if !p.is_absolute()
                || p.components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(AppErrorPayload::new(
                    "EXPORT_PATH_INVALID",
                    "Export destination must be a direct absolute path.",
                    format!("Rejected path: {raw}"),
                    "Choose a valid folder via Save dialog.",
                    false,
                ));
            }
            p
        }
        None => {
            let dir = state.data_dir.join("diagnostics");
            let _ = std::fs::create_dir_all(&dir);
            dir.join(format!(
                "antibits_support_bundle_{}.json",
                Utc::now().format("%Y%m%dT%H%M%SZ")
            ))
        }
    };

    if let Some(parent) = export_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppErrorPayload::new(
                "EXPORT_DIR_FAILED",
                "Could not create diagnostics export directory.",
                e.to_string(),
                "Select a writable directory.",
                true,
            )
        })?;
    }

    let settings = state.db.load_settings().ok();
    let audit = state.db.verify_audit_chain().ok();
    let (db_ok, db_msg) = state
        .db
        .check_integrity()
        .unwrap_or((state.db_integrity_ok, state.db_integrity_message.clone()));
    let discovery = state.db.load_cached_discovery().ok();
    let engine_cache = state.db.load_engine_cache().ok();
    let jobs = state.db.list_pipeline_jobs(20).unwrap_or_default();
    let dep_runs = state.db.list_dependency_runs(10).unwrap_or_default();
    let logs = state.logs.snapshot(200);

    let bundle = serde_json::json!({
        "format": "antibits.support_diagnostics.v1",
        "exportedAt": Utc::now().to_rfc3339(),
        "application": {
            "name": "Antibits",
            "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "schemaVersion": CURRENT_SCHEMA_VERSION,
        },
        "coreSecurity": {
            "dbIntegrityOk": db_ok,
            "dbIntegrityDetail": db_msg,
            "singleInstancePrimary": !state.instance_guard.is_secondary_instance(),
            "dpapiVaultAvailable": cfg!(target_os = "windows"),
            "auditChain": audit,
        },
        "settings": settings,
        "systemProfile": discovery.as_ref().and_then(|d| d.system_profile.as_ref()),
        "toolInventorySummary": discovery.as_ref().map(|d| serde_json::json!({
            "totalRegistered": d.tools.len(),
            "verification": d.verification,
        })),
        "engineHealth": engine_cache.as_ref().and_then(|e| e.health.as_ref()),
        "recentJobsCount": jobs.len(),
        "recentDependencyRunsCount": dep_runs.len(),
        "diagnosticLogs": logs,
    });

    let pretty = serde_json::to_string_pretty(&bundle).map_err(|e| {
        AppErrorPayload::new(
            "EXPORT_SERIALIZE_FAILED",
            "Failed serializing diagnostics bundle.",
            e.to_string(),
            "Retry export.",
            true,
        )
    })?;
    let redacted = redact_sensitive(&pretty);

    let mut hasher = Sha256::new();
    hasher.update(redacted.as_bytes());
    let digest = hasher.finalize();
    let sha256: String = digest.iter().map(|b| format!("{b:02x}")).collect();

    let tmp_path = export_path.with_extension("json.tmp");
    std::fs::write(&tmp_path, redacted.as_bytes()).map_err(|e| {
        AppErrorPayload::new(
            "EXPORT_WRITE_FAILED",
            "Failed writing diagnostics bundle.",
            e.to_string(),
            "Check disk space and folder write permissions.",
            true,
        )
    })?;
    std::fs::rename(&tmp_path, &export_path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        AppErrorPayload::new(
            "EXPORT_COMMIT_FAILED",
            "Failed finalizing diagnostics bundle file.",
            e.to_string(),
            "Choose a different output location.",
            true,
        )
    })?;

    let _ = state.db.append_audit_chain_event(
        "diagnostics",
        "export_support_bundle",
        &serde_json::json!({
            "outputPath": export_path.to_string_lossy(),
            "sha256": sha256,
            "sizeBytes": redacted.len(),
        }),
    );

    state.logs.push(
        LogLevel::Info,
        "diagnostics",
        format!(
            "Exported redacted support diagnostics bundle to {} ({} bytes, SHA-256 {}...).",
            export_path.display(),
            redacted.len(),
            &sha256[..12]
        ),
        None,
    );

    Ok(SupportDiagnosticsExportResult {
        output_path: export_path.to_string_lossy().to_string(),
        size_bytes: redacted.len() as u64,
        sha256,
        included_sections: vec![
            "application".into(),
            "coreSecurity".into(),
            "settings".into(),
            "systemProfile".into(),
            "toolInventorySummary".into(),
            "engineHealth".into(),
            "diagnosticLogs".into(),
        ],
    })
}
