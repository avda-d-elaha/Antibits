pub mod ai_store;
pub mod audit_chain;
pub mod cleanroom_store;
pub mod dependencies_store;
pub mod jobs_store;

use crate::configuration::AppSettings;
use crate::diagnostics::AppErrorPayload;
use crate::discovery::registry::build_verification_summary;
use crate::discovery::types::{
    CachedDiscoveryBundle, CapabilityMapping, OnboardingState, SetupMode, SystemProfile,
    ToolComponent,
};
use crate::engine::types::{
    CachedEngineStateBundle, EngineCapabilityDescriptor, EngineHealthReport, EngineRunRecord,
    EngineStepResult, EngineStepStatus, OperationPreset, OperationSelectionMode,
};
use crate::engine::wsl_bridge::built_in_operation_presets;
use crate::projects::types::RecentProjectRecord;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

const MIGRATION_0001: &str = include_str!("../../../migrations/0001_initial_foundation.sql");
const MIGRATION_0002: &str = include_str!("../../../migrations/0002_environment_and_tools.sql");
const MIGRATION_0003: &str = include_str!("../../../migrations/0003_engine_integration.sql");
const MIGRATION_0004: &str = include_str!("../../../migrations/0004_job_management.sql");
const MIGRATION_0005: &str = include_str!("../../../migrations/0005_ai_assistant.sql");
const MIGRATION_0006: &str = include_str!("../../../migrations/0006_dependency_management.sql");
const MIGRATION_0007: &str =
    include_str!("../../../migrations/0007_core_hardening_and_audit_chain.sql");
const MIGRATION_0008: &str =
    include_str!("../../../migrations/0008_tool_verified_integrations.sql");
const MIGRATION_0009: &str = include_str!("../../../migrations/0009_cleanroom_workbench.sql");
pub const CURRENT_SCHEMA_VERSION: i64 = 9;
const SETTINGS_KEY: &str = "app_settings_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceLayoutState {
    pub active_activity: String,
    pub sidebar_visible: bool,
    pub assistant_visible: bool,
    pub bottom_panel_visible: bool,
    pub split_view_enabled: bool,
    pub active_bottom_tab: String,
    pub open_tab_ids: Vec<String>,
    pub active_tab_id: String,
    pub secondary_tab_id: Option<String>,
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            active_activity: "home".to_string(),
            sidebar_visible: true,
            assistant_visible: true,
            bottom_panel_visible: true,
            split_view_enabled: false,
            active_bottom_tab: "logs".to_string(),
            open_tab_ids: vec!["welcome".to_string()],
            active_tab_id: "welcome".to_string(),
            secondary_tab_id: None,
        }
    }
}

pub struct Database {
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppErrorPayload> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|err| {
                AppErrorPayload::new(
                    "DB_DIR_CREATE_FAILED",
                    "Could not create local application data directory.",
                    format!("Failed to create {}: {}", parent.display(), err),
                    "Check disk space and folder permissions under your user AppData directory.",
                    true,
                )
            })?;
        }

        let conn = Connection::open(path).map_err(|err| {
            AppErrorPayload::new(
                "DB_OPEN_FAILED",
                "Failed to open local Antibits SQLite database.",
                format!("SQLite open error at {}: {}", path.display(), err),
                "Ensure another process is not locking the database file and retry.",
                true,
            )
        })?;

        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")
            .map_err(|err| {
                AppErrorPayload::new(
                    "DB_PRAGMA_FAILED",
                    "Failed to configure SQLite durability settings.",
                    err.to_string(),
                    "Retry launching Antibits or inspect local storage health.",
                    true,
                )
            })?;

        let db = Self {
            conn: Mutex::new(conn),
            path: path.to_path_buf(),
        };
        db.run_migrations()?;
        Ok(db)
    }

    pub fn db_path(&self) -> &Path {
        &self.path
    }

    pub(super) fn lock_conn(
        &self,
        op: &str,
    ) -> Result<std::sync::MutexGuard<'_, Connection>, AppErrorPayload> {
        self.conn.lock().map_err(|_| {
            AppErrorPayload::new(
                "DB_LOCK_POISONED",
                "Internal database lock error.",
                format!("Mutex poisoned during {op}."),
                "Restart Antibits to recover database access.",
                true,
            )
        })
    }

    fn run_migrations(&self) -> Result<(), AppErrorPayload> {
        // Automatic pre-migration backup when upgrading an existing database file
        let prior_version: i64 = {
            let guard = self.lock_conn("check_prior_schema_version")?;
            let has_table: bool = guard
                .query_row(
                    "SELECT COUNT(1) FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
                    [],
                    |r| r.get::<_, i64>(0),
                )
                .map(|c| c > 0)
                .unwrap_or(false);
            if has_table {
                guard
                    .query_row(
                        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap_or(0)
            } else {
                0
            }
        };

        if prior_version > 0 && prior_version < CURRENT_SCHEMA_VERSION && self.path.is_file() {
            if let Ok(guard) = self.lock_conn("pre_migration_checkpoint") {
                let _ = guard.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            }
            let backup_name = format!(
                "{}.bak.v{}",
                self.path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("antibits.db"),
                prior_version
            );
            let backup_path = self.path.with_file_name(backup_name);
            let _ = std::fs::copy(&self.path, &backup_path);
        }

        let mut guard = self.lock_conn("run_migrations")?;
        let tx = guard.transaction().map_err(|err| {
            AppErrorPayload::new(
                "DB_MIGRATION_TX_FAILED",
                "Failed to start database migration transaction.",
                err.to_string(),
                "Restart Antibits or inspect the SQLite file.",
                true,
            )
        })?;

        let migrations: [(i64, &str, &str); 9] = [
            (1, "0001_initial_foundation", MIGRATION_0001),
            (2, "0002_environment_and_tools", MIGRATION_0002),
            (3, "0003_engine_integration", MIGRATION_0003),
            (4, "0004_job_management", MIGRATION_0004),
            (5, "0005_ai_assistant", MIGRATION_0005),
            (6, "0006_dependency_management", MIGRATION_0006),
            (7, "0007_core_hardening_and_audit_chain", MIGRATION_0007),
            (8, "0008_tool_verified_integrations", MIGRATION_0008),
            (9, "0009_cleanroom_workbench", MIGRATION_0009),
        ];

        for (version, name, sql) in migrations {
            tx.execute_batch(sql).map_err(|err| {
                AppErrorPayload::new(
                    format!("DB_MIGRATION_{version:04}_FAILED"),
                    format!("Database schema migration {name} failed."),
                    err.to_string(),
                    "Your project files were not modified. Check application logs for details.",
                    false,
                )
            })?;

            let exists: Option<i64> = tx
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|err| {
                    AppErrorPayload::new(
                        "DB_MIGRATION_CHECK_FAILED",
                        "Could not verify database migration state.",
                        err.to_string(),
                        "Retry launching Antibits.",
                        true,
                    )
                })?;

            if exists.is_none() {
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                    params![version, name, Utc::now().to_rfc3339()],
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "DB_MIGRATION_RECORD_FAILED",
                        "Failed to record schema migration version.",
                        err.to_string(),
                        "Retry launching Antibits.",
                        true,
                    )
                })?;
            }
        }

        tx.commit().map_err(|err| {
            AppErrorPayload::new(
                "DB_MIGRATION_COMMIT_FAILED",
                "Failed to commit database migration.",
                err.to_string(),
                "Check available disk space and retry.",
                true,
            )
        })?;

        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, AppErrorPayload> {
        let guard = self.lock_conn("load_settings")?;
        let raw: Option<String> = guard
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                params![SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "SETTINGS_READ_FAILED",
                    "Unable to read saved settings from database.",
                    err.to_string(),
                    "Using defaults or retry opening Settings.",
                    true,
                )
            })?;

        match raw {
            Some(json) => serde_json::from_str::<AppSettings>(&json).map_err(|err| {
                AppErrorPayload::new(
                    "SETTINGS_CORRUPTED",
                    "Saved settings could not be parsed. You can reset settings to defaults.",
                    err.to_string(),
                    "Click 'Reset to Defaults' in Settings to restore valid configuration.",
                    false,
                )
            }),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), AppErrorPayload> {
        settings.validate()?;
        let json = serde_json::to_string(settings).map_err(|err| {
            AppErrorPayload::new(
                "SETTINGS_SERIALIZE_FAILED",
                "Unable to serialize settings.",
                err.to_string(),
                "Verify all setting values and try saving again.",
                false,
            )
        })?;

        let guard = self.lock_conn("save_settings")?;
        guard
            .execute(
                "INSERT INTO app_settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![SETTINGS_KEY, json, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "SETTINGS_WRITE_FAILED",
                    "Unable to persist application settings.",
                    err.to_string(),
                    "Verify disk space and retry saving.",
                    true,
                )
            })?;

        Ok(())
    }

    pub fn load_workspace_layout(&self) -> Result<WorkspaceLayoutState, AppErrorPayload> {
        let guard = self.lock_conn("load_workspace_layout")?;
        let raw: Option<String> = guard
            .query_row(
                "SELECT state_json FROM workspace_state WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "LAYOUT_READ_FAILED",
                    "Could not read saved workspace layout.",
                    err.to_string(),
                    "Default layout will be restored.",
                    true,
                )
            })?;

        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(WorkspaceLayoutState::default()),
        }
    }

    pub fn save_workspace_layout(
        &self,
        layout: &WorkspaceLayoutState,
    ) -> Result<(), AppErrorPayload> {
        let json = serde_json::to_string(layout).map_err(|err| {
            AppErrorPayload::new(
                "LAYOUT_SERIALIZE_FAILED",
                "Failed to serialize workspace layout.",
                err.to_string(),
                "Try resetting the workspace layout from the View menu.",
                false,
            )
        })?;

        let guard = self.lock_conn("save_workspace_layout")?;
        guard
            .execute(
                "INSERT INTO workspace_state (id, state_json, updated_at)
                 VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET state_json = excluded.state_json, updated_at = excluded.updated_at",
                params![json, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "LAYOUT_WRITE_FAILED",
                    "Failed to save workspace layout.",
                    err.to_string(),
                    "Verify disk space and retry.",
                    true,
                )
            })?;

        Ok(())
    }

    // --- Phase 2: Onboarding & Cached Discovery Persistence ---

    pub fn load_onboarding_state(&self) -> Result<OnboardingState, AppErrorPayload> {
        let guard = self.lock_conn("load_onboarding_state")?;

        let has_cache: bool = guard
            .query_row(
                "SELECT COUNT(1) FROM tool_registry_cache WHERE id = 1",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|c| c > 0)
            .unwrap_or(false);

        let row: Option<(i64, Option<String>, String, Option<String>)> = guard
            .query_row(
                "SELECT completed, setup_mode, selected_component_ids_json, completed_at
                 FROM onboarding_state WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "ONBOARDING_READ_FAILED",
                    "Could not read onboarding status from local database.",
                    err.to_string(),
                    "Retry launching Antibits.",
                    true,
                )
            })?;

        match row {
            Some((completed, mode_str, ids_json, completed_at_str)) => {
                let setup_mode = mode_str
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<SetupMode>(&format!("\"{s}\"")).ok());
                let selected_component_ids: Vec<String> =
                    serde_json::from_str(&ids_json).unwrap_or_default();
                let completed_at = completed_at_str
                    .as_deref()
                    .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                    .map(|dt| dt.with_timezone(&Utc));

                Ok(OnboardingState {
                    completed: completed != 0,
                    setup_mode,
                    selected_component_ids,
                    completed_at,
                    has_cached_discovery: has_cache,
                })
            }
            None => Ok(OnboardingState {
                completed: false,
                setup_mode: None,
                selected_component_ids: Vec::new(),
                completed_at: None,
                has_cached_discovery: has_cache,
            }),
        }
    }

    pub fn save_onboarding_state(
        &self,
        completed: bool,
        setup_mode: Option<SetupMode>,
        selected_ids: &[String],
    ) -> Result<OnboardingState, AppErrorPayload> {
        let now = Utc::now();
        let mode_str = setup_mode
            .as_ref()
            .and_then(|m| serde_json::to_string(m).ok())
            .map(|s| s.trim_matches('"').to_string());
        let ids_json = serde_json::to_string(selected_ids).unwrap_or_else(|_| "[]".to_string());
        let completed_at = if completed {
            Some(now.to_rfc3339())
        } else {
            None
        };

        {
            let guard = self.lock_conn("save_onboarding_state")?;
            guard
                .execute(
                    "INSERT INTO onboarding_state (id, completed, setup_mode, selected_component_ids_json, completed_at, updated_at)
                     VALUES (1, ?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(id) DO UPDATE SET
                       completed = excluded.completed,
                       setup_mode = excluded.setup_mode,
                       selected_component_ids_json = excluded.selected_component_ids_json,
                       completed_at = excluded.completed_at,
                       updated_at = excluded.updated_at",
                    params![
                        if completed { 1 } else { 0 },
                        mode_str,
                        ids_json,
                        completed_at,
                        now.to_rfc3339()
                    ],
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "ONBOARDING_WRITE_FAILED",
                        "Failed to persist onboarding completion state.",
                        err.to_string(),
                        "Check local disk space and retry.",
                        true,
                    )
                })?;
        }
        self.load_onboarding_state()
    }

    pub fn save_system_profile(&self, profile: &SystemProfile) -> Result<(), AppErrorPayload> {
        let json = serde_json::to_string(profile).map_err(|err| {
            AppErrorPayload::new(
                "PROFILE_SERIALIZE_FAILED",
                "Failed to serialize system profile.",
                err.to_string(),
                "Retry detection.",
                true,
            )
        })?;
        let guard = self.lock_conn("save_system_profile")?;
        guard
            .execute(
                "INSERT INTO environment_snapshots (id, snapshot_json, captured_at)
                 VALUES (1, ?1, ?2)
                 ON CONFLICT(id) DO UPDATE SET snapshot_json = excluded.snapshot_json, captured_at = excluded.captured_at",
                params![json, profile.captured_at.to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "PROFILE_WRITE_FAILED",
                    "Failed to cache detected system profile.",
                    err.to_string(),
                    "Check local disk space and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn save_cached_tools(
        &self,
        tools: &[ToolComponent],
        capabilities: &[CapabilityMapping],
    ) -> Result<(), AppErrorPayload> {
        let tools_json = serde_json::to_string(tools).map_err(|err| {
            AppErrorPayload::new(
                "TOOLS_SERIALIZE_FAILED",
                "Failed to serialize discovered tools.",
                err.to_string(),
                "Retry tool discovery.",
                true,
            )
        })?;
        let caps_json = serde_json::to_string(capabilities).map_err(|err| {
            AppErrorPayload::new(
                "CAPS_SERIALIZE_FAILED",
                "Failed to serialize capability map.",
                err.to_string(),
                "Retry tool discovery.",
                true,
            )
        })?;
        let guard = self.lock_conn("save_cached_tools")?;
        guard
            .execute(
                "INSERT INTO tool_registry_cache (id, tools_json, capabilities_json, captured_at)
                 VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   tools_json = excluded.tools_json,
                   capabilities_json = excluded.capabilities_json,
                   captured_at = excluded.captured_at",
                params![tools_json, caps_json, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "TOOLS_WRITE_FAILED",
                    "Failed to cache discovered tool inventory.",
                    err.to_string(),
                    "Check disk space and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn load_cached_discovery(&self) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
        let guard = self.lock_conn("load_cached_discovery")?;

        let profile_row: Option<(String, String)> = guard
            .query_row(
                "SELECT snapshot_json, captured_at FROM environment_snapshots WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "CACHE_READ_FAILED",
                    "Failed to load cached system profile.",
                    err.to_string(),
                    "Run Rescan to rebuild cached environment information.",
                    true,
                )
            })?;

        let tools_row: Option<(String, String, String)> = guard
            .query_row(
                "SELECT tools_json, capabilities_json, captured_at FROM tool_registry_cache WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "CACHE_READ_FAILED",
                    "Failed to load cached tool inventory.",
                    err.to_string(),
                    "Run Rescan in Tool Manager.",
                    true,
                )
            })?;

        let system_profile = profile_row
            .as_ref()
            .and_then(|(json, _)| serde_json::from_str::<SystemProfile>(json).ok());
        let (tools, capabilities, captured_at_str) = match tools_row {
            Some((t_json, c_json, ts)) => (
                serde_json::from_str::<Vec<ToolComponent>>(&t_json).unwrap_or_default(),
                serde_json::from_str::<Vec<CapabilityMapping>>(&c_json).unwrap_or_default(),
                Some(ts),
            ),
            None => (Vec::new(), Vec::new(), profile_row.map(|(_, ts)| ts)),
        };

        let verification = if !tools.is_empty() {
            Some(build_verification_summary(&tools, &capabilities))
        } else {
            None
        };

        let captured_at = captured_at_str
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        Ok(CachedDiscoveryBundle {
            system_profile,
            tools,
            capabilities,
            verification,
            captured_at,
        })
    }

    pub fn load_tool_overrides(&self) -> Result<HashMap<String, String>, AppErrorPayload> {
        let guard = self.lock_conn("load_tool_overrides")?;
        let mut stmt = guard
            .prepare("SELECT tool_id, custom_path FROM tool_user_overrides WHERE custom_path IS NOT NULL")
            .map_err(|err| {
                AppErrorPayload::new(
                    "OVERRIDE_QUERY_FAILED",
                    "Could not read user tool path overrides.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;

        let mut map = HashMap::new();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|err| {
                AppErrorPayload::new(
                    "OVERRIDE_READ_FAILED",
                    "Failed iterating tool overrides.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        for pair in rows.flatten() {
            map.insert(pair.0, pair.1);
        }
        Ok(map)
    }

    pub fn set_tool_override(
        &self,
        tool_id: &str,
        custom_path: &str,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("set_tool_override")?;
        guard
            .execute(
                "INSERT INTO tool_user_overrides (tool_id, custom_path, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(tool_id) DO UPDATE SET custom_path = excluded.custom_path, updated_at = excluded.updated_at",
                params![tool_id, custom_path, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "OVERRIDE_WRITE_FAILED",
                    "Failed to save custom tool location.",
                    err.to_string(),
                    "Check local storage permissions and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn clear_tool_override(&self, tool_id: &str) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("clear_tool_override")?;
        guard
            .execute(
                "DELETE FROM tool_user_overrides WHERE tool_id = ?1",
                params![tool_id],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "OVERRIDE_DELETE_FAILED",
                    "Failed to remove custom tool path override.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn load_verified_integrations(&self) -> Result<HashMap<String, String>, AppErrorPayload> {
        let guard = self.lock_conn("load_verified_integrations")?;
        let mut stmt = guard
            .prepare(
                "SELECT tool_id, note FROM tool_verified_integrations WHERE status = 'integrated'",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "INTEGRATION_QUERY_FAILED",
                    "Could not read verified tool integrations.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        let mut map = HashMap::new();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|err| {
                AppErrorPayload::new(
                    "INTEGRATION_READ_FAILED",
                    "Failed reading verified tool integrations.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        for pair in rows.flatten() {
            map.insert(pair.0, pair.1);
        }
        Ok(map)
    }

    pub fn set_verified_integration(
        &self,
        tool_id: &str,
        note: &str,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("set_verified_integration")?;
        guard
            .execute(
                "INSERT INTO tool_verified_integrations (tool_id, status, note, verified_at)
                 VALUES (?1, 'integrated', ?2, ?3)
                 ON CONFLICT(tool_id) DO UPDATE SET
                   status = 'integrated',
                   note = excluded.note,
                   verified_at = excluded.verified_at",
                params![tool_id, note, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "INTEGRATION_WRITE_FAILED",
                    "Failed saving verified tool integration state.",
                    err.to_string(),
                    "Check SQLite permissions and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    // --- Phase 3: Recent Projects Persistence ---

    pub fn upsert_recent_project(
        &self,
        id: &str,
        name: &str,
        manifest_path: &str,
        input_type: &str,
        created_at: &str,
        last_opened_at: &str,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("upsert_recent_project")?;
        guard
            .execute(
                "INSERT INTO recent_projects (id, name, manifest_path, input_type, last_opened_at, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(manifest_path) DO UPDATE SET
                   id = excluded.id,
                   name = excluded.name,
                   input_type = excluded.input_type,
                   last_opened_at = excluded.last_opened_at",
                params![id, name, manifest_path, input_type, last_opened_at, created_at],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "RECENT_PROJECT_WRITE_FAILED",
                    "Failed updating Recent Projects history.",
                    err.to_string(),
                    "Project manifest was saved; recent history can be refreshed later.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn list_recent_projects(
        &self,
        limit: usize,
    ) -> Result<Vec<RecentProjectRecord>, AppErrorPayload> {
        let guard = self.lock_conn("list_recent_projects")?;
        let mut stmt = guard
            .prepare(
                "SELECT id, name, manifest_path, input_type, last_opened_at, created_at
                 FROM recent_projects
                 ORDER BY last_opened_at DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "RECENT_PROJECT_QUERY_FAILED",
                    "Could not load Recent Projects from local database.",
                    err.to_string(),
                    "Retry opening Home.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![limit.min(50) as i64], |r| {
                let manifest_path: String = r.get(2)?;
                let exists = Path::new(&manifest_path).is_file();
                Ok(RecentProjectRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    manifest_path,
                    input_type: r.get(3)?,
                    last_opened_at: r.get(4)?,
                    created_at: r.get(5)?,
                    manifest_exists: exists,
                })
            })
            .map_err(|err| {
                AppErrorPayload::new(
                    "RECENT_PROJECT_ITER_FAILED",
                    "Failed reading recent project rows.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;

        Ok(rows.flatten().collect())
    }

    pub fn remove_recent_project(&self, manifest_path: &str) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("remove_recent_project")?;
        guard
            .execute(
                "DELETE FROM recent_projects WHERE manifest_path = ?1",
                params![manifest_path],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "RECENT_PROJECT_DELETE_FAILED",
                    "Failed removing recent project entry.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(())
    }

    // --- Phase 4: Engine Cache, Operation Presets & Read-Only Run History ---

    pub fn save_engine_cache(
        &self,
        health: &EngineHealthReport,
        capabilities: &[EngineCapabilityDescriptor],
    ) -> Result<(), AppErrorPayload> {
        let health_json = serde_json::to_string(health).map_err(|err| {
            AppErrorPayload::new(
                "ENGINE_CACHE_SERIALIZE_FAILED",
                "Failed serializing engine health report.",
                err.to_string(),
                "Retry checking engine health.",
                true,
            )
        })?;
        let caps_json = serde_json::to_string(capabilities).map_err(|err| {
            AppErrorPayload::new(
                "ENGINE_CACHE_SERIALIZE_FAILED",
                "Failed serializing engine capabilities.",
                err.to_string(),
                "Retry capability discovery.",
                true,
            )
        })?;

        let guard = self.lock_conn("save_engine_cache")?;
        guard
            .execute(
                "INSERT INTO engine_cache (id, health_json, capabilities_json, captured_at)
                 VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   health_json = excluded.health_json,
                   capabilities_json = excluded.capabilities_json,
                   captured_at = excluded.captured_at",
                params![health_json, caps_json, Utc::now().to_rfc3339()],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_CACHE_WRITE_FAILED",
                    "Failed caching engine health and capability snapshot.",
                    err.to_string(),
                    "Verify local disk space and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn load_engine_cache(&self) -> Result<CachedEngineStateBundle, AppErrorPayload> {
        let guard = self.lock_conn("load_engine_cache")?;
        let row: Option<(String, String, String)> = guard
            .query_row(
                "SELECT health_json, capabilities_json, captured_at FROM engine_cache WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_CACHE_READ_FAILED",
                    "Could not load cached engine state from SQLite.",
                    err.to_string(),
                    "Run Check Engine Health to refresh.",
                    true,
                )
            })?;

        match row {
            Some((h_json, c_json, ts)) => {
                let health = serde_json::from_str::<EngineHealthReport>(&h_json).ok();
                let capabilities = serde_json::from_str::<Vec<EngineCapabilityDescriptor>>(&c_json)
                    .unwrap_or_default();
                let captured_at = DateTime::parse_from_rfc3339(&ts)
                    .ok()
                    .map(|d| d.with_timezone(&Utc));
                Ok(CachedEngineStateBundle {
                    health,
                    capabilities,
                    captured_at,
                })
            }
            None => Ok(CachedEngineStateBundle {
                health: None,
                capabilities: Vec::new(),
                captured_at: None,
            }),
        }
    }

    pub fn list_operation_presets(&self) -> Result<Vec<OperationPreset>, AppErrorPayload> {
        let mut presets = built_in_operation_presets();
        let guard = self.lock_conn("list_operation_presets")?;
        let mut stmt = guard
            .prepare(
                "SELECT id, name, description, operation_ids_json, created_at, updated_at
                 FROM operation_presets
                 ORDER BY updated_at DESC",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "PRESET_QUERY_FAILED",
                    "Could not load saved operation presets.",
                    err.to_string(),
                    "Retry opening Execution Plan.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map([], |r| {
                let ops_json: String = r.get(3)?;
                let created_str: String = r.get(4)?;
                let updated_str: String = r.get(5)?;
                Ok(OperationPreset {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    operation_ids: serde_json::from_str(&ops_json).unwrap_or_default(),
                    built_in: false,
                    created_at: DateTime::parse_from_rfc3339(&created_str)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                    updated_at: DateTime::parse_from_rfc3339(&updated_str)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .map_err(|err| {
                AppErrorPayload::new(
                    "PRESET_ITER_FAILED",
                    "Failed reading operation preset records.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;

        for p in rows.flatten() {
            presets.push(p);
        }
        Ok(presets)
    }

    pub fn save_operation_preset(
        &self,
        id: Option<&str>,
        name: &str,
        description: &str,
        operation_ids: &[String],
    ) -> Result<OperationPreset, AppErrorPayload> {
        let clean_name = name.trim();
        if clean_name.is_empty() || clean_name.len() > 80 {
            return Err(AppErrorPayload::new(
                "PRESET_NAME_INVALID",
                "Preset name must be between 1 and 80 characters.",
                format!("Invalid preset name length: {}", clean_name.len()),
                "Enter a concise descriptive preset name.",
                false,
            ));
        }
        if operation_ids.is_empty() {
            return Err(AppErrorPayload::new(
                "PRESET_OPS_EMPTY",
                "Select at least one read-only operation to save a preset.",
                "Empty operation_ids list.",
                "Check one or more supported operations before saving the preset.",
                false,
            ));
        }
        if let Some(pid) = id {
            if pid.starts_with("builtin-") {
                return Err(AppErrorPayload::new(
                    "PRESET_BUILTIN_IMMUTABLE",
                    "Built-in presets cannot be overwritten. Save under a new name instead.",
                    format!("Attempted to modify built-in preset {pid}"),
                    "Provide a new preset name to create a custom preset.",
                    false,
                ));
            }
        }

        let now = Utc::now();
        let preset_id = id
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                format!(
                    "preset-{}",
                    Uuid::new_v4().simple().to_string()[..8].to_lowercase()
                )
            });
        let ops_json = serde_json::to_string(operation_ids).unwrap_or_else(|_| "[]".to_string());
        let now_str = now.to_rfc3339();

        let guard = self.lock_conn("save_operation_preset")?;
        guard
            .execute(
                "INSERT INTO operation_presets (id, name, description, operation_ids_json, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET
                   name = excluded.name,
                   description = excluded.description,
                   operation_ids_json = excluded.operation_ids_json,
                   updated_at = excluded.updated_at",
                params![preset_id, clean_name, description.trim(), ops_json, now_str, now_str],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "PRESET_WRITE_FAILED",
                    "Could not save operation preset (preset names must be unique).",
                    err.to_string(),
                    "Choose a unique preset name and retry.",
                    false,
                )
            })?;

        Ok(OperationPreset {
            id: preset_id,
            name: clean_name.to_string(),
            description: description.trim().to_string(),
            operation_ids: operation_ids.to_vec(),
            built_in: false,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn delete_operation_preset(&self, id: &str) -> Result<(), AppErrorPayload> {
        if id.starts_with("builtin-") {
            return Err(AppErrorPayload::new(
                "PRESET_BUILTIN_PROTECTED",
                "Built-in presets cannot be deleted.",
                format!("Blocked deletion of built-in preset '{id}'."),
                "Only custom user presets can be deleted.",
                false,
            ));
        }
        let guard = self.lock_conn("delete_operation_preset")?;
        guard
            .execute("DELETE FROM operation_presets WHERE id = ?1", params![id])
            .map_err(|err| {
                AppErrorPayload::new(
                    "PRESET_DELETE_FAILED",
                    "Failed deleting operation preset.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn save_engine_run(&self, run: &EngineRunRecord) -> Result<(), AppErrorPayload> {
        let mode_str = serde_json::to_string(&run.mode)
            .map(|s| s.trim_matches('"').to_string())
            .unwrap_or_else(|_| "recommended".to_string());
        let status_str = serde_json::to_string(&run.status)
            .map(|s| s.trim_matches('"').to_string())
            .unwrap_or_else(|_| "completed".to_string());
        let steps_json = serde_json::to_string(&run.steps).unwrap_or_else(|_| "[]".to_string());

        let guard = self.lock_conn("save_engine_run")?;
        guard
            .execute(
                "INSERT INTO engine_runs (
                   run_id, correlation_id, dedup_key, project_id, project_name, target_path,
                   mode, preset_name, status, started_at, finished_at, duration_ms,
                   steps_json, summary, error_message
                 )
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(run_id) DO UPDATE SET
                   status = excluded.status,
                   finished_at = excluded.finished_at,
                   duration_ms = excluded.duration_ms,
                   steps_json = excluded.steps_json,
                   summary = excluded.summary,
                   error_message = excluded.error_message",
                params![
                    run.run_id,
                    run.correlation_id,
                    run.dedup_key,
                    run.project_id,
                    run.project_name,
                    run.target_path,
                    mode_str,
                    run.preset_name,
                    status_str,
                    run.started_at.to_rfc3339(),
                    run.finished_at.map(|d| d.to_rfc3339()),
                    run.duration_ms as i64,
                    steps_json,
                    run.summary,
                    run.error_message,
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_RUN_WRITE_FAILED",
                    "Failed persisting engine run record to SQLite.",
                    err.to_string(),
                    "Check available disk space and retry.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn list_engine_runs(&self, limit: usize) -> Result<Vec<EngineRunRecord>, AppErrorPayload> {
        let guard = self.lock_conn("list_engine_runs")?;
        let mut stmt = guard
            .prepare(
                "SELECT run_id, correlation_id, dedup_key, project_id, project_name, target_path,
                        mode, preset_name, status, started_at, finished_at, duration_ms,
                        steps_json, summary, error_message
                 FROM engine_runs
                 ORDER BY started_at DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_RUN_QUERY_FAILED",
                    "Could not load persisted engine runs.",
                    err.to_string(),
                    "Retry loading run history.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![limit.min(100) as i64], Self::map_engine_run_row)
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_RUN_ITER_FAILED",
                    "Failed iterating engine run history.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;

        Ok(rows.flatten().collect())
    }

    pub fn get_engine_run(&self, run_id: &str) -> Result<Option<EngineRunRecord>, AppErrorPayload> {
        let guard = self.lock_conn("get_engine_run")?;
        guard
            .query_row(
                "SELECT run_id, correlation_id, dedup_key, project_id, project_name, target_path,
                        mode, preset_name, status, started_at, finished_at, duration_ms,
                        steps_json, summary, error_message
                 FROM engine_runs
                 WHERE run_id = ?1",
                params![run_id],
                Self::map_engine_run_row,
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "ENGINE_RUN_READ_FAILED",
                    "Failed loading requested engine run.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })
    }

    fn map_engine_run_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<EngineRunRecord> {
        let mode_str: String = r.get(6)?;
        let status_str: String = r.get(8)?;
        let started_str: String = r.get(9)?;
        let finished_str: Option<String> = r.get(10)?;
        let duration_i64: i64 = r.get(11)?;
        let steps_json: String = r.get(12)?;

        let mode = serde_json::from_str::<OperationSelectionMode>(&format!("\"{mode_str}\""))
            .unwrap_or(OperationSelectionMode::Recommended);
        let status = serde_json::from_str::<EngineStepStatus>(&format!("\"{status_str}\""))
            .unwrap_or(EngineStepStatus::Completed);
        let started_at = DateTime::parse_from_rfc3339(&started_str)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());
        let finished_at = finished_str
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        let steps: Vec<EngineStepResult> = serde_json::from_str(&steps_json).unwrap_or_default();

        Ok(EngineRunRecord {
            run_id: r.get(0)?,
            correlation_id: r.get(1)?,
            dedup_key: r.get(2)?,
            project_id: r.get(3)?,
            project_name: r.get(4)?,
            target_path: r.get(5)?,
            mode,
            preset_name: r.get(7)?,
            status,
            started_at,
            finished_at,
            duration_ms: duration_i64.max(0) as u64,
            steps,
            summary: r.get(13)?,
            error_message: r.get(14)?,
            saved_report_path: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn database_migrations_and_settings_round_trip() {
        let dir = tempdir().unwrap();
        let db_file = dir.path().join("antibits_test.db");

        let db = Database::open(&db_file).unwrap();
        let initial = db.load_settings().unwrap();
        assert_eq!(initial.appearance.accent_color, "#8B5CF6");

        let mut updated = initial.clone();
        updated.appearance.accent_color = "#34D399".to_string();
        updated.appearance.reduced_motion = true;
        db.save_settings(&updated).unwrap();

        let db2 = Database::open(&db_file).unwrap();
        let loaded = db2.load_settings().unwrap();
        assert_eq!(loaded.appearance.accent_color, "#34D399");
        assert!(loaded.appearance.reduced_motion);
    }

    #[test]
    fn workspace_layout_round_trip() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("layout.db")).unwrap();

        let layout = WorkspaceLayoutState {
            split_view_enabled: true,
            open_tab_ids: vec!["welcome".into(), "settings".into()],
            active_tab_id: "settings".into(),
            secondary_tab_id: Some("welcome".into()),
            ..WorkspaceLayoutState::default()
        };

        db.save_workspace_layout(&layout).unwrap();
        let loaded = db.load_workspace_layout().unwrap();
        assert!(loaded.split_view_enabled);
        assert_eq!(loaded.active_tab_id, "settings");
        assert_eq!(loaded.secondary_tab_id.as_deref(), Some("welcome"));
    }

    #[test]
    fn onboarding_and_tool_overrides_persist() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("phase2.db")).unwrap();

        let initial = db.load_onboarding_state().unwrap();
        assert!(!initial.completed);
        assert!(!initial.has_cached_discovery);

        let saved = db
            .save_onboarding_state(true, Some(SetupMode::Recommended), &["git-win".into()])
            .unwrap();
        assert!(saved.completed);
        assert_eq!(saved.setup_mode, Some(SetupMode::Recommended));
        assert_eq!(saved.selected_component_ids, vec!["git-win".to_string()]);

        db.set_tool_override("ghidra", "/opt/ghidra").unwrap();
        let overrides = db.load_tool_overrides().unwrap();
        assert_eq!(
            overrides.get("ghidra").map(String::as_str),
            Some("/opt/ghidra")
        );

        db.clear_tool_override("ghidra").unwrap();
        assert!(db.load_tool_overrides().unwrap().is_empty());
    }

    #[test]
    fn engine_cache_presets_and_runs_round_trip() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("phase4.db")).unwrap();

        let initial_presets = db.list_operation_presets().unwrap();
        assert!(initial_presets.iter().any(|p| p.built_in));

        let saved_preset = db
            .save_operation_preset(
                None,
                "Quick DLL Audit",
                "Validate + Classify",
                &["rea_controller_validate_path".into(), "rea_classify".into()],
            )
            .unwrap();
        assert!(!saved_preset.built_in);
        assert_eq!(saved_preset.name, "Quick DLL Audit");

        // Built-in preset cannot be deleted
        assert_eq!(
            db.delete_operation_preset("builtin-pe-readonly-triage")
                .unwrap_err()
                .code,
            "PRESET_BUILTIN_PROTECTED"
        );

        db.delete_operation_preset(&saved_preset.id).unwrap();

        let run = EngineRunRecord {
            run_id: "RUN-TEST0001".to_string(),
            correlation_id: "AB-ENG-12345678".to_string(),
            dedup_key: "p1|sample.dll|rea_classify".to_string(),
            project_id: Some("p1".to_string()),
            project_name: Some("Sample".to_string()),
            target_path: Some(r"D:\REA-Sandbox\Input\original.dll".to_string()),
            mode: OperationSelectionMode::Recommended,
            preset_name: None,
            status: EngineStepStatus::Completed,
            started_at: Utc::now(),
            finished_at: Some(Utc::now()),
            duration_ms: 350,
            steps: Vec::new(),
            summary: "1/1 completed".to_string(),
            error_message: None,
            saved_report_path: None,
        };
        db.save_engine_run(&run).unwrap();
        let fetched = db.get_engine_run("RUN-TEST0001").unwrap().unwrap();
        assert_eq!(fetched.correlation_id, "AB-ENG-12345678");
        assert_eq!(db.list_engine_runs(10).unwrap().len(), 1);
    }
}
