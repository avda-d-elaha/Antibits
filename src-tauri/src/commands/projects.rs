use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::logging::LogLevel;
use crate::projects::explorer::{
    enumerate_directory_bounded, read_safe_text_preview as load_text_preview_sync,
};
use crate::projects::manifest::{
    atomic_write_manifest, build_input_ref, default_projects_dir, into_loaded_project,
    primary_input_type_label, read_and_migrate_manifest, sanitize_project_slug,
    validate_manifest_destination, verify_manifest_inputs,
};
use crate::projects::types::{
    DirectoryEnumerationResult, InputSyncStatus, LoadedProject, ProjectConfiguration,
    ProjectManifest, RecentProjectRecord, SafeTextPreview, CURRENT_MANIFEST_SCHEMA_VERSION,
};
use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::State;
use uuid::Uuid;

fn record_recent(state: &State<'_, AppState>, manifest: &ProjectManifest, manifest_path: &Path) {
    let _ = state.db.upsert_recent_project(
        &manifest.project_id,
        &manifest.project_name,
        &manifest_path.to_string_lossy(),
        &primary_input_type_label(manifest),
        &manifest.created_at.to_rfc3339(),
        &manifest.last_opened_at.to_rfc3339(),
    );
}

fn resolve_new_manifest_path(
    project_name: &str,
    custom_manifest_path: Option<String>,
    settings_root: &str,
) -> Result<PathBuf, AppErrorPayload> {
    if let Some(custom) = custom_manifest_path {
        if !custom.trim().is_empty() {
            return validate_manifest_destination(&custom);
        }
    }

    let base_dir = if !settings_root.trim().is_empty() {
        PathBuf::from(settings_root.trim())
    } else {
        default_projects_dir()
    };

    let slug = sanitize_project_slug(project_name);
    let mut candidate = base_dir.join(format!("{slug}.antibits"));
    if candidate.exists() {
        let suffix = &Uuid::new_v4().to_string()[..6];
        candidate = base_dir.join(format!("{slug}-{suffix}.antibits"));
    }
    Ok(candidate)
}

#[tauri::command]
pub fn list_recent_projects(
    state: State<'_, AppState>,
) -> Result<Vec<RecentProjectRecord>, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    state
        .db
        .list_recent_projects(settings.general.max_recent_projects as usize)
}

#[tauri::command]
pub fn remove_recent_project(
    manifest_path: String,
    state: State<'_, AppState>,
) -> Result<(), AppErrorPayload> {
    state.db.remove_recent_project(&manifest_path)?;
    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Removed '{}' from Recent Projects list (files preserved).",
            manifest_path
        ),
        None,
    );
    Ok(())
}

#[tauri::command]
pub async fn create_project(
    project_name: String,
    initial_input_path: Option<String>,
    custom_manifest_path: Option<String>,
    selected_environment: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let trimmed_name = project_name.trim().to_string();
    if trimmed_name.is_empty() {
        return Err(AppErrorPayload::new(
            "PROJECT_NAME_EMPTY",
            "Please provide a name for the new project.",
            "Empty projectName passed to create_project.",
            "Enter a descriptive project name.",
            false,
        ));
    }

    let settings = state.db.load_settings()?;
    let manifest_path = resolve_new_manifest_path(
        &trimmed_name,
        custom_manifest_path,
        &settings.workspace.projects_root,
    )?;

    let initial_input = match initial_input_path {
        Some(p) if !p.trim().is_empty() => {
            let input_ref = tokio::task::spawn_blocking(move || build_input_ref(&p))
                .await
                .map_err(|err| {
                    AppErrorPayload::new(
                        "PROJECT_INPUT_TASK_FAILED",
                        "Failed while inspecting initial project input.",
                        err.to_string(),
                        "Retry creating the project.",
                        true,
                    )
                })??;
            Some(input_ref)
        }
        _ => None,
    };

    let now = Utc::now();
    let manifest = ProjectManifest {
        schema_version: CURRENT_MANIFEST_SCHEMA_VERSION,
        project_id: Uuid::new_v4().to_string(),
        project_name: trimmed_name.clone(),
        created_at: now,
        last_opened_at: now,
        inputs: initial_input.into_iter().collect(),
        configuration: ProjectConfiguration {
            selected_environment: selected_environment
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Windows 11 x64 + WSL2 Ubuntu".to_string()),
            notes: notes.unwrap_or_default(),
            preferred_workflow_mode: "recommended".to_string(),
            preserve_original_inputs: true,
        },
        execution_history: Vec::new(),
        artifacts: Vec::new(),
        reports: Vec::new(),
        checkpoints: Vec::new(),
    };

    let mtime = atomic_write_manifest(&manifest_path, &manifest, None)?;
    record_recent(&state, &manifest, &manifest_path);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Created project '{}' ({} input(s)) at {} (atomic write).",
            manifest.project_name,
            manifest.inputs.len(),
            manifest_path.display()
        ),
        None,
    );

    Ok(into_loaded_project(
        manifest,
        &manifest_path,
        mtime,
        0,
        0,
        None,
    ))
}

#[tauri::command]
pub async fn open_project(
    manifest_path: String,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let dest_clone = dest.clone();

    let (mut manifest, migrated_from, disk_mtime) =
        tokio::task::spawn_blocking(move || read_and_migrate_manifest(&dest_clone))
            .await
            .map_err(|err| {
                AppErrorPayload::new(
                    "PROJECT_OPEN_TASK_FAILED",
                    "Project load background task failed.",
                    err.to_string(),
                    "Retry opening the project.",
                    true,
                )
            })??;

    // Verify all inputs on disk (SHA-256 + existence check) without executing anything
    let (verified_manifest, changed_count, missing_count) =
        tokio::task::spawn_blocking(move || {
            let (changed, missing) = verify_manifest_inputs(&mut manifest);
            (manifest, changed, missing)
        })
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "PROJECT_VERIFY_TASK_FAILED",
                "Failed verifying project inputs.",
                err.to_string(),
                "Retry opening the project.",
                true,
            )
        })?;

    let mut final_manifest = verified_manifest;
    final_manifest.last_opened_at = Utc::now();
    let new_mtime = atomic_write_manifest(&dest, &final_manifest, disk_mtime)?;
    record_recent(&state, &final_manifest, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Opened project '{}' ({} inputs: {} changed, {} missing).",
            final_manifest.project_name,
            final_manifest.inputs.len(),
            changed_count,
            missing_count
        ),
        None,
    );

    Ok(into_loaded_project(
        final_manifest,
        &dest,
        new_mtime,
        changed_count,
        missing_count,
        migrated_from,
    ))
}

#[tauri::command]
pub fn save_project(
    manifest_path: String,
    manifest: ProjectManifest,
    expected_disk_mtime_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let new_mtime = atomic_write_manifest(&dest, &manifest, expected_disk_mtime_ms)?;
    record_recent(&state, &manifest, &dest);

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Saved project '{}' atomically to {}.",
            manifest.project_name,
            dest.display()
        ),
        None,
    );

    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub fn save_project_as(
    destination_path: String,
    manifest: ProjectManifest,
    allow_overwrite: Option<bool>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&destination_path)?;
    if dest.exists() && !allow_overwrite.unwrap_or(false) {
        return Err(AppErrorPayload::new(
            "MANIFEST_ALREADY_EXISTS",
            "A project file already exists at that destination.",
            format!("Refused accidental overwrite of {}", dest.display()),
            "Choose a different filename or explicitly confirm overwrite.",
            false,
        ));
    }

    let new_mtime = atomic_write_manifest(&dest, &manifest, None)?;
    record_recent(&state, &manifest, &dest);

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Saved project copy '{}' to {}.",
            manifest.project_name,
            dest.display()
        ),
        None,
    );

    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub fn rename_project(
    manifest_path: String,
    new_name: String,
    expected_disk_mtime_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let trimmed = new_name.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppErrorPayload::new(
            "PROJECT_NAME_EMPTY",
            "Project name cannot be empty.",
            "Empty newName passed to rename_project.",
            "Enter a valid name.",
            false,
        ));
    }

    let dest = validate_manifest_destination(&manifest_path)?;
    let (mut manifest, _, disk_mtime) = read_and_migrate_manifest(&dest)?;
    let old_name = manifest.project_name.clone();
    manifest.project_name = trimmed;
    let new_mtime = atomic_write_manifest(&dest, &manifest, expected_disk_mtime_ms.or(disk_mtime))?;
    record_recent(&state, &manifest, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Renamed project '{}' -> '{}'.",
            old_name, manifest.project_name
        ),
        None,
    );

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub fn duplicate_project_config(
    source_manifest_path: String,
    new_name: String,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let src = validate_manifest_destination(&source_manifest_path)?;
    let (mut cloned, _, _) = read_and_migrate_manifest(&src)?;
    let settings = state.db.load_settings()?;

    let clean_name = if new_name.trim().is_empty() {
        format!("{} (Copy)", cloned.project_name)
    } else {
        new_name.trim().to_string()
    };

    let now = Utc::now();
    cloned.project_id = Uuid::new_v4().to_string();
    cloned.project_name = clean_name.clone();
    cloned.created_at = now;
    cloned.last_opened_at = now;
    // Duplicate configuration cleanly without carrying stale execution runs
    cloned.execution_history.clear();
    cloned.checkpoints.clear();

    let dest = resolve_new_manifest_path(&clean_name, None, &settings.workspace.projects_root)?;
    let mtime = atomic_write_manifest(&dest, &cloned, None)?;
    record_recent(&state, &cloned, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Duplicated project configuration '{}' -> {}.",
            clean_name,
            dest.display()
        ),
        None,
    );

    let changed = cloned
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = cloned
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    Ok(into_loaded_project(
        cloned, &dest, mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub fn export_project_metadata(
    manifest_path: String,
    export_path: String,
    state: State<'_, AppState>,
) -> Result<String, AppErrorPayload> {
    let src = validate_manifest_destination(&manifest_path)?;
    let (manifest, _, _) = read_and_migrate_manifest(&src)?;

    let trimmed = export_path.trim().trim_matches('"');
    let dest = PathBuf::from(trimmed);
    if !dest.is_absolute() || trimmed.contains("..") {
        return Err(AppErrorPayload::new(
            "EXPORT_PATH_INVALID",
            "Export destination must be a valid absolute file path.",
            format!("Invalid export path: {trimmed}"),
            "Use the save dialog to choose a valid .json export path.",
            false,
        ));
    }

    atomic_write_manifest(&dest, &manifest, None)?;
    state.logs.push(
        LogLevel::Info,
        "projects",
        format!("Exported sanitized project metadata to {}.", dest.display()),
        None,
    );
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn add_project_input(
    manifest_path: String,
    input_path: String,
    expected_disk_mtime_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let (mut manifest, _, disk_mtime) = read_and_migrate_manifest(&dest)?;

    let input_ref = tokio::task::spawn_blocking(move || build_input_ref(&input_path))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "INPUT_ADD_TASK_FAILED",
                "Failed while validating and fingerprinting the selected input.",
                err.to_string(),
                "Retry importing the file or directory.",
                true,
            )
        })??;

    // Duplicate reference detection (Section 10)
    if manifest.inputs.iter().any(|existing| {
        existing
            .normalized_path
            .eq_ignore_ascii_case(&input_ref.normalized_path)
    }) {
        return Err(AppErrorPayload::new(
            "PROJECT_DUPLICATE_INPUT",
            format!(
                "'{}' is already referenced in this project.",
                input_ref.file_name
            ),
            format!("Duplicate path rejected: {}", input_ref.normalized_path),
            "Inspect the existing reference in Project Explorer or refresh its fingerprint.",
            false,
        ));
    }

    let added_name = input_ref.file_name.clone();
    manifest.inputs.push(input_ref);
    let new_mtime = atomic_write_manifest(&dest, &manifest, expected_disk_mtime_ms.or(disk_mtime))?;
    record_recent(&state, &manifest, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Imported '{}' read-only into '{}' (SHA-256 fingerprinted, non-executed).",
            added_name, manifest.project_name
        ),
        None,
    );

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub fn remove_project_input(
    manifest_path: String,
    input_id: String,
    expected_disk_mtime_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let (mut manifest, _, disk_mtime) = read_and_migrate_manifest(&dest)?;
    manifest.inputs.retain(|i| i.id != input_id);

    let new_mtime = atomic_write_manifest(&dest, &manifest, expected_disk_mtime_ms.or(disk_mtime))?;
    record_recent(&state, &manifest, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Removed input reference '{}' from '{}' (original source file untouched on disk).",
            input_id, manifest.project_name
        ),
        None,
    );

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub async fn relocate_project_input(
    manifest_path: String,
    input_id: String,
    new_path: String,
    expected_disk_mtime_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let (mut manifest, _, disk_mtime) = read_and_migrate_manifest(&dest)?;

    let replacement = tokio::task::spawn_blocking(move || build_input_ref(&new_path))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "INPUT_RELOCATE_TASK_FAILED",
                "Failed while validating the relocated input path.",
                err.to_string(),
                "Retry locating the file.",
                true,
            )
        })??;

    let Some(target) = manifest.inputs.iter_mut().find(|i| i.id == input_id) else {
        return Err(AppErrorPayload::new(
            "INPUT_REF_NOT_FOUND",
            "The requested input reference no longer exists in this project.",
            format!("Missing input_id={input_id}"),
            "Reload the project to refresh its input list.",
            false,
        ));
    };

    target.original_path = replacement.original_path;
    target.normalized_path = replacement.normalized_path;
    target.file_name = replacement.file_name;
    target.extension = replacement.extension;
    target.input_kind = replacement.input_kind;
    target.is_directory = replacement.is_directory;
    target.size_bytes = replacement.size_bytes;
    target.read_only = replacement.read_only;
    target.fingerprint_sha256 = replacement.fingerprint_sha256;
    target.modified_at = replacement.modified_at;
    target.status = InputSyncStatus::Ok;
    target.warnings = replacement.warnings;
    target.exceeds_rea_260_limit = replacement.exceeds_rea_260_limit;

    let new_mtime = atomic_write_manifest(&dest, &manifest, expected_disk_mtime_ms.or(disk_mtime))?;
    record_recent(&state, &manifest, &dest);

    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Relocated missing input '{}' and verified SHA-256 fingerprint.",
            input_id
        ),
        None,
    );

    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();
    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    Ok(into_loaded_project(
        manifest, &dest, new_mtime, changed, missing, None,
    ))
}

#[tauri::command]
pub async fn verify_project_inputs(
    manifest_path: String,
    accept_changed_fingerprints: Option<bool>,
    state: State<'_, AppState>,
) -> Result<LoadedProject, AppErrorPayload> {
    let dest = validate_manifest_destination(&manifest_path)?;
    let (mut manifest, _, disk_mtime) = read_and_migrate_manifest(&dest)?;
    let accept = accept_changed_fingerprints.unwrap_or(false);

    let (verified_manifest, changed, missing) = tokio::task::spawn_blocking(move || {
        let (mut chg, mis) = verify_manifest_inputs(&mut manifest);
        if accept && chg > 0 {
            for inp in &mut manifest.inputs {
                if inp.status == InputSyncStatus::Changed && !inp.is_directory {
                    if let Ok(fresh) = build_input_ref(&inp.normalized_path) {
                        inp.fingerprint_sha256 = fresh.fingerprint_sha256;
                        inp.size_bytes = fresh.size_bytes;
                        inp.modified_at = fresh.modified_at;
                        inp.status = InputSyncStatus::Ok;
                    }
                }
            }
            chg = manifest
                .inputs
                .iter()
                .filter(|i| i.status == InputSyncStatus::Changed)
                .count();
        }
        (manifest, chg, mis)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "PROJECT_VERIFY_FAILED",
            "Input integrity verification task failed.",
            err.to_string(),
            "Retry input verification.",
            true,
        )
    })?;

    let new_mtime = atomic_write_manifest(&dest, &verified_manifest, disk_mtime)?;
    state.logs.push(
        LogLevel::Info,
        "projects",
        format!(
            "Verified {} input(s) in '{}' ({} changed, {} missing).",
            verified_manifest.inputs.len(),
            verified_manifest.project_name,
            changed,
            missing
        ),
        None,
    );
    Ok(into_loaded_project(
        verified_manifest,
        &dest,
        new_mtime,
        changed,
        missing,
        None,
    ))
}

#[tauri::command]
pub fn cancel_directory_enumeration(state: State<'_, AppState>) {
    state.dir_enum_cancel.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub async fn enumerate_project_directory(
    root_path: String,
    max_depth: Option<usize>,
    max_entries: Option<usize>,
    state: State<'_, AppState>,
) -> Result<DirectoryEnumerationResult, AppErrorPayload> {
    state.dir_enum_cancel.store(false, Ordering::Relaxed);
    let cancel = state.dir_enum_cancel.clone();

    let res = tokio::task::spawn_blocking(move || {
        enumerate_directory_bounded(&root_path, max_depth, max_entries, &cancel)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DIR_ENUM_TASK_FAILED",
            "Directory enumeration task failed.",
            err.to_string(),
            "Retry browsing the folder.",
            true,
        )
    })??;

    Ok(res)
}

#[tauri::command]
pub async fn read_safe_text_preview(path: String) -> Result<SafeTextPreview, AppErrorPayload> {
    tokio::task::spawn_blocking(move || load_text_preview_sync(&path))
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "TEXT_PREVIEW_TASK_FAILED",
                "Text preview background task failed.",
                err.to_string(),
                "Retry opening the file.",
                true,
            )
        })?
}
