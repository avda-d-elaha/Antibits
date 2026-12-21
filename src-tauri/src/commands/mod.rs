pub mod ai;
pub mod analysis;
pub mod cleanroom;
pub mod dependencies;
pub mod discovery;
pub mod engine;
pub mod hardening;
pub mod jobs;
pub mod projects;

use crate::adapters::{planned_adapter_specs, AdapterContractSpec};
use crate::configuration::AppSettings;
use crate::database::{Database, WorkspaceLayoutState, CURRENT_SCHEMA_VERSION};
use crate::diagnostics::AppErrorPayload;
use crate::engine::{EngineBridge, EngineStatusSnapshot, WslReaEngineBridge};
use crate::jobs::JobRuntimeController;
use crate::logging::{DiagnosticLogEntry, LogLevel, LogRingBuffer};
use crate::resources::{ResourceMonitor, SystemMetricsSnapshot};
use crate::security::single_instance::SingleInstanceGuard;
use crate::security::{validate_and_inspect_path, PathInspectionResult};
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tauri::State;

pub struct AppState {
    pub db: Arc<Database>,
    pub data_dir: PathBuf,
    pub instance_guard: SingleInstanceGuard,
    pub db_integrity_ok: bool,
    pub db_integrity_message: String,
    pub logs: Arc<LogRingBuffer>,
    pub resources: ResourceMonitor,
    pub engine: Box<dyn EngineBridge>,
    pub job_runtime: Arc<JobRuntimeController>,
    pub discovery_cancel: Arc<AtomicBool>,
    pub dir_enum_cancel: Arc<AtomicBool>,
    pub engine_cancel: Arc<AtomicBool>,
    pub ai_cancel: Arc<AtomicBool>,
    pub dep_cancel: Arc<AtomicBool>,
    pub active_engine_runs: Mutex<HashSet<String>>,
}

impl AppState {
    pub fn initialize() -> Result<Self, AppErrorPayload> {
        let instance_guard = SingleInstanceGuard::acquire();
        Self::initialize_with_guard(instance_guard)
    }

    pub fn initialize_with_guard(
        instance_guard: SingleInstanceGuard,
    ) -> Result<Self, AppErrorPayload> {
        let data_dir = std::env::var("ANTIBITS_DATA_DIR")
            .ok()
            .map(|s| PathBuf::from(s.trim()))
            .filter(|p| {
                p.is_absolute()
                    && !p
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
            })
            .unwrap_or_else(|| {
                directories::ProjectDirs::from("local", "Antibits", "Antibits")
                    .map(|d| d.data_local_dir().to_path_buf())
                    .unwrap_or_else(|| std::env::temp_dir().join("Antibits"))
            });

        crate::logging::install_panic_hook(data_dir.join("logs"));

        let db_path = data_dir.join("antibits.db");
        let db = Arc::new(Database::open(&db_path)?);
        let (db_integrity_ok, db_integrity_message) = db
            .check_integrity()
            .unwrap_or((false, "Integrity check unavailable".to_string()));

        let _ = db.append_audit_chain_event(
            "runtime",
            "app_boot",
            &serde_json::json!({
                "version": env!("CARGO_PKG_VERSION"),
                "schemaVersion": CURRENT_SCHEMA_VERSION,
                "dbIntegrityOk": db_integrity_ok,
                "singleInstancePrimary": !instance_guard.is_secondary_instance(),
            }),
        );

        let recovered_jobs = db.recover_interrupted_jobs_on_startup().unwrap_or_default();

        let cached_engine_status = db
            .load_engine_cache()
            .ok()
            .and_then(|b| b.health)
            .map(|h| h.status);

        let logs = Arc::new(LogRingBuffer::new());
        logs.push(
            LogLevel::Info,
            "runtime",
            format!(
                "Antibits 0.1.0 initialized (PeerG · AGPL-3.0). SQLite schema v{} ({}) at {}.",
                CURRENT_SCHEMA_VERSION,
                if db_integrity_ok {
                    "integrity OK"
                } else {
                    "integrity WARN"
                },
                db_path.display()
            ),
            None,
        );
        if instance_guard.is_secondary_instance() {
            logs.push(
                LogLevel::Warn,
                "security",
                "Another Antibits instance is already active on this session (named mutex detected). Concurrent edits share SQLite WAL mode.",
                None,
            );
        }
        if !recovered_jobs.is_empty() {
            logs.push(
                LogLevel::Warn,
                "recovery",
                format!(
                    "Detected {} interrupted job(s) from a previous unexpected shutdown ({}). Resumable checkpoints preserved.",
                    recovered_jobs.len(),
                    recovered_jobs.join(", ")
                ),
                None,
            );
        }
        logs.push(
            LogLevel::Info,
            "engine",
            "WSL2 Read-Only Engine Bridge, Offline Mathematical PE Core & Tamper-Evident Audit Chain ready.",
            None,
        );

        Ok(Self {
            db,
            data_dir,
            instance_guard,
            db_integrity_ok,
            db_integrity_message,
            logs,
            resources: ResourceMonitor::new(),
            engine: Box::new(WslReaEngineBridge::new(cached_engine_status)),
            job_runtime: Arc::new(JobRuntimeController::new()),
            discovery_cancel: Arc::new(AtomicBool::new(false)),
            dir_enum_cancel: Arc::new(AtomicBool::new(false)),
            engine_cancel: Arc::new(AtomicBool::new(false)),
            ai_cancel: Arc::new(AtomicBool::new(false)),
            dep_cancel: Arc::new(AtomicBool::new(false)),
            active_engine_runs: Mutex::new(HashSet::new()),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppMetadata {
    pub name: String,
    pub version: String,
    pub phase: u8,
    pub phase_label: String,
    pub platform: String,
    pub arch: String,
    pub database_path: String,
    pub schema_version: i64,
    pub single_instance_primary: bool,
    pub db_integrity_ok: bool,
    pub live_engine_execution: bool,
    pub planned_adapters: Vec<AdapterContractSpec>,
}

#[tauri::command]
pub fn get_app_metadata(state: State<'_, AppState>) -> AppMetadata {
    let status = state.engine.status();
    AppMetadata {
        name: "Antibits".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        phase: 9,
        phase_label: "v0.1.0 Public Release — Founded & Developed by PeerG (AGPL-3.0)".to_string(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        database_path: state.db.db_path().to_string_lossy().to_string(),
        schema_version: CURRENT_SCHEMA_VERSION,
        single_instance_primary: !state.instance_guard.is_secondary_instance(),
        db_integrity_ok: state.db_integrity_ok,
        live_engine_execution: status.live_execution_enabled,
        planned_adapters: planned_adapter_specs(),
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppErrorPayload> {
    state.db.load_settings()
}

#[tauri::command]
pub fn save_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, AppErrorPayload> {
    state.db.save_settings(&settings)?;
    state.logs.push(
        LogLevel::Info,
        "settings",
        "Application settings validated and persisted to SQLite.",
        None,
    );
    Ok(settings)
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<AppSettings, AppErrorPayload> {
    let defaults = AppSettings::default();
    state.db.save_settings(&defaults)?;
    state.logs.push(
        LogLevel::Info,
        "settings",
        "Application settings reset to validated factory defaults.",
        None,
    );
    Ok(defaults)
}

#[tauri::command]
pub fn get_workspace_layout(
    state: State<'_, AppState>,
) -> Result<WorkspaceLayoutState, AppErrorPayload> {
    state.db.load_workspace_layout()
}

#[tauri::command]
pub fn save_workspace_layout(
    layout: WorkspaceLayoutState,
    state: State<'_, AppState>,
) -> Result<(), AppErrorPayload> {
    state.db.save_workspace_layout(&layout)
}

#[tauri::command]
pub fn inspect_import_path(
    path: String,
    state: State<'_, AppState>,
) -> Result<PathInspectionResult, AppErrorPayload> {
    let result = validate_and_inspect_path(&path);
    match &result {
        Ok(info) => {
            state.logs.push(
                LogLevel::Info,
                "imports",
                format!(
                    "Validated read-only path '{}' ({:?}, non-executed).",
                    info.file_name, info.input_kind
                ),
                None,
            );
        }
        Err(err) => {
            state.logs.push(
                LogLevel::Warn,
                "imports",
                format!("Path validation rejected [{}]: {}", err.code, err.message),
                Some(err.diagnostic_id.clone()),
            );
        }
    }
    result
}

#[tauri::command]
pub fn get_system_metrics(state: State<'_, AppState>) -> SystemMetricsSnapshot {
    state.resources.sample()
}

#[tauri::command]
pub fn get_engine_status(state: State<'_, AppState>) -> EngineStatusSnapshot {
    state.engine.status()
}

#[tauri::command]
pub fn get_diagnostic_logs(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Vec<DiagnosticLogEntry> {
    state.logs.snapshot(limit.unwrap_or(200))
}

pub const ANTIBITS_GITHUB_URL: &str = "https://github.com/avda-d-elaha/Antibits";

/// Opens the official Antibits GitHub repository URL strictly using native Win32 ShellExecuteW.
/// Hardcoded URL — never accepts arbitrary user-supplied URLs or shell strings.
#[tauri::command]
pub fn open_github_repository() -> Result<String, AppErrorPayload> {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::c_void;
        use std::ptr;

        #[link(name = "shell32")]
        extern "system" {
            fn ShellExecuteW(
                hwnd: *mut c_void,
                lp_operation: *const u16,
                lp_file: *const u16,
                lp_parameters: *const u16,
                lp_directory: *const u16,
                n_show_cmd: i32,
            ) -> isize;
        }

        const SW_SHOWNORMAL: i32 = 1;
        let op: Vec<u16> = "open\0".encode_utf16().collect();
        let url: Vec<u16> = format!("{ANTIBITS_GITHUB_URL}\0").encode_utf16().collect();
        let rc = unsafe {
            ShellExecuteW(
                ptr::null_mut(),
                op.as_ptr(),
                url.as_ptr(),
                ptr::null(),
                ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if rc <= 32 {
            return Err(AppErrorPayload::new(
                "OPEN_GITHUB_FAILED",
                "Could not open the Antibits GitHub repository in your default browser.",
                format!("ShellExecuteW returned code {rc}"),
                "Visit https://github.com/avda-d-elaha/Antibits directly in your browser.",
                true,
            ));
        }
        Ok(ANTIBITS_GITHUB_URL.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(ANTIBITS_GITHUB_URL.to_string())
    }
}
