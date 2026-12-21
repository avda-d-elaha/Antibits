use crate::diagnostics::AppErrorPayload;
use crate::projects::types::{
    InputSyncStatus, LoadedProject, ProjectConfiguration, ProjectInputRef, ProjectManifest,
    CURRENT_MANIFEST_SCHEMA_VERSION,
};
use crate::security::{validate_and_inspect_path, ImportInputKind};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;
use uuid::Uuid;

const HASH_CHUNK_SIZE: usize = 65_536;

pub fn default_projects_dir() -> PathBuf {
    directories::ProjectDirs::from("local", "Antibits", "Antibits")
        .map(|d| d.data_local_dir().join("projects"))
        .unwrap_or_else(|| std::env::temp_dir().join("Antibits").join("projects"))
}

pub fn sanitize_project_slug(name: &str) -> String {
    let mut slug: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else if c.is_whitespace() {
                '-'
            } else {
                '_'
            }
        })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let trimmed = slug.trim_matches(|c| c == '-' || c == '_' || c == '.');
    let base = if trimmed.is_empty() {
        "antibits-project".to_string()
    } else {
        trimmed.chars().take(64).collect()
    };

    // Guard against reserved Windows device names
    let upper = base.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        format!("{base}-project")
    } else {
        base
    }
}

pub fn validate_manifest_destination(raw_path: &str) -> Result<PathBuf, AppErrorPayload> {
    let trimmed = raw_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppErrorPayload::new(
            "MANIFEST_PATH_EMPTY",
            "Please provide a destination path for the .antibits project file.",
            "Empty manifest path supplied.",
            "Choose a folder or file path for the project manifest.",
            false,
        ));
    }
    if trimmed.contains('\0') || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppErrorPayload::new(
            "MANIFEST_PATH_INVALID",
            "The manifest path contains unsupported control characters.",
            "Rejected control characters in manifest path.",
            "Use a standard filesystem path.",
            false,
        ));
    }

    let mut path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppErrorPayload::new(
            "MANIFEST_PATH_RELATIVE",
            "Project manifest path must be an absolute path.",
            format!("Relative manifest path rejected: {trimmed}"),
            "Select a destination using the save dialog or provide a full path.",
            false,
        ));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppErrorPayload::new(
                "MANIFEST_PATH_TRAVERSAL",
                "Parent directory traversal ('..') is not allowed in project paths.",
                format!("Traversal rejected in manifest path: {trimmed}"),
                "Provide a canonical project file path.",
                false,
            ));
        }
    }

    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| !e.eq_ignore_ascii_case("antibits"))
        .unwrap_or(true)
    {
        path.set_extension("antibits");
    }

    Ok(path)
}

pub fn get_file_mtime_ms(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
}

pub fn get_file_modified_utc(path: &Path) -> Option<DateTime<Utc>> {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .map(DateTime::<Utc>::from)
}

/// Streaming read-only SHA-256 fingerprint (uses 64 KB buffer; never executes or alters target).
pub fn compute_file_sha256(path: &Path) -> Result<String, AppErrorPayload> {
    let mut file = File::open(path).map_err(|err| {
        AppErrorPayload::new(
            "INPUT_HASH_OPEN_FAILED",
            "Unable to open imported file for read-only fingerprinting.",
            format!("Failed opening {}: {}", path.display(), err),
            "Verify read permissions and that the file is not exclusively locked.",
            true,
        )
    })?;

    let mut hasher = Sha256::new();
    let mut buf = [0u8; HASH_CHUNK_SIZE];
    loop {
        let n = file.read(&mut buf).map_err(|err| {
            AppErrorPayload::new(
                "INPUT_HASH_READ_FAILED",
                "Failed reading imported file while computing SHA-256 fingerprint.",
                format!("Read error on {}: {}", path.display(), err),
                "Check drive connectivity and retry.",
                true,
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Ensures secrets/credentials are never written into `.antibits` manifests (Section 11).
pub fn reject_credentials_in_manifest(manifest: &ProjectManifest) -> Result<(), AppErrorPayload> {
    let haystacks = [
        manifest.project_name.as_str(),
        manifest.configuration.notes.as_str(),
    ];
    let forbidden_markers = [
        "-----BEGIN PRIVATE KEY-----",
        "-----BEGIN RSA PRIVATE KEY-----",
        "ghp_",
        "sk-live-",
        "Bearer ",
        "password=",
        "api_key=",
    ];
    for text in haystacks {
        let lower = text.to_ascii_lowercase();
        for marker in forbidden_markers {
            if lower.contains(&marker.to_ascii_lowercase()) {
                return Err(AppErrorPayload::new(
                    "MANIFEST_CREDENTIALS_FORBIDDEN",
                    "Credentials and secrets must never be stored in .antibits project manifests.",
                    format!("Detected forbidden credential marker '{marker}' in manifest fields."),
                    "Remove sensitive tokens or keys from project notes before saving.",
                    false,
                ));
            }
        }
    }
    Ok(())
}

/// Atomic manifest writer with optional optimistic-concurrency mtime check.
pub fn atomic_write_manifest(
    path: &Path,
    manifest: &ProjectManifest,
    expected_mtime_ms: Option<u64>,
) -> Result<Option<u64>, AppErrorPayload> {
    reject_credentials_in_manifest(manifest)?;

    if let Some(expected) = expected_mtime_ms {
        if let Some(actual) = get_file_mtime_ms(path) {
            if actual != expected {
                return Err(AppErrorPayload::new(
                    "MANIFEST_CONCURRENT_MODIFICATION",
                    "This project file was modified outside this session since it was loaded.",
                    format!(
                        "Expected mtime {expected}ms but found {actual}ms on {}.",
                        path.display()
                    ),
                    "Use 'Save As' to preserve both versions or reload the project to inspect external changes.",
                    false,
                ));
            }
        }
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            AppErrorPayload::new(
                "MANIFEST_DIR_CREATE_FAILED",
                "Could not create directory for the project manifest.",
                format!("create_dir_all({}) failed: {}", parent.display(), err),
                "Verify drive availability and write permissions.",
                true,
            )
        })?;
    }

    let json = serde_json::to_string_pretty(manifest).map_err(|err| {
        AppErrorPayload::new(
            "MANIFEST_SERIALIZE_FAILED",
            "Failed to serialize project manifest.",
            err.to_string(),
            "Inspect project configuration fields and retry.",
            false,
        )
    })?;

    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("project"),
        Uuid::new_v4()
    );
    let tmp_path = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(tmp_name);

    {
        let mut tmp_file = File::create(&tmp_path).map_err(|err| {
            AppErrorPayload::new(
                "MANIFEST_TEMP_CREATE_FAILED",
                "Could not create temporary file for atomic project save.",
                format!("Failed creating {}: {}", tmp_path.display(), err),
                "Check available disk space and directory write permissions.",
                true,
            )
        })?;
        tmp_file.write_all(json.as_bytes()).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            AppErrorPayload::new(
                "MANIFEST_TEMP_WRITE_FAILED",
                "Failed writing project manifest data.",
                err.to_string(),
                "Verify sufficient disk space and retry saving.",
                true,
            )
        })?;
        tmp_file.sync_all().map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            AppErrorPayload::new(
                "MANIFEST_SYNC_FAILED",
                "Failed flushing project manifest to disk.",
                err.to_string(),
                "Check drive health and retry.",
                true,
            )
        })?;
    }

    fs::rename(&tmp_path, path).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        AppErrorPayload::new(
            "MANIFEST_ATOMIC_RENAME_FAILED",
            "Failed committing project manifest atomically.",
            format!(
                "rename({} -> {}) failed: {}",
                tmp_path.display(),
                path.display(),
                err
            ),
            "Ensure the manifest file is not locked by another application and retry.",
            true,
        )
    })?;

    Ok(get_file_mtime_ms(path))
}

/// Reads and migrates a `.antibits` manifest (supports v0 -> v1 migration; rejects future schemas).
pub fn read_and_migrate_manifest(
    path: &Path,
) -> Result<(ProjectManifest, Option<u32>, Option<u64>), AppErrorPayload> {
    if !path.is_file() {
        return Err(AppErrorPayload::new(
            "MANIFEST_NOT_FOUND",
            "The selected .antibits project file could not be found.",
            format!("File does not exist: {}", path.display()),
            "Check if the drive is connected or remove the stale entry from Recent Projects.",
            true,
        ));
    }

    let raw = fs::read_to_string(path).map_err(|err| {
        AppErrorPayload::new(
            "MANIFEST_READ_FAILED",
            "Unable to read the .antibits project file.",
            format!("read_to_string({}) failed: {}", path.display(), err),
            "Verify read permissions and file integrity.",
            true,
        )
    })?;

    let cleaned = raw.trim_start_matches('\u{FEFF}');
    let mut val: serde_json::Value = serde_json::from_str(cleaned).map_err(|err| {
        AppErrorPayload::new(
            "MANIFEST_CORRUPTED",
            "This .antibits project file contains invalid JSON and could not be opened.",
            format!("JSON parse error in {}: {}", path.display(), err),
            "Your original imported files were not modified. Restore a backup or create a new project referencing the same inputs.",
            false,
        )
    })?;

    let version = val
        .get("schemaVersion")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;

    let mut migrated_from = None;
    if version > CURRENT_MANIFEST_SCHEMA_VERSION {
        return Err(AppErrorPayload::new(
            "MANIFEST_UNSUPPORTED_VERSION",
            format!(
                "This project uses manifest schema v{version}, which is newer than Antibits' supported schema v{CURRENT_MANIFEST_SCHEMA_VERSION}."
            ),
            format!("Unsupported schemaVersion={version} in {}", path.display()),
            "Upgrade Antibits before opening this project file.",
            false,
        ));
    }

    if version == 0 {
        migrated_from = Some(0);
        if let Some(obj) = val.as_object_mut() {
            obj.insert(
                "schemaVersion".to_string(),
                serde_json::json!(CURRENT_MANIFEST_SCHEMA_VERSION),
            );
            obj.entry("inputs").or_insert_with(|| serde_json::json!([]));
            obj.entry("configuration")
                .or_insert_with(|| serde_json::to_value(ProjectConfiguration::default()).unwrap());
            obj.entry("executionHistory")
                .or_insert_with(|| serde_json::json!([]));
            obj.entry("artifacts")
                .or_insert_with(|| serde_json::json!([]));
            obj.entry("reports")
                .or_insert_with(|| serde_json::json!([]));
            obj.entry("checkpoints")
                .or_insert_with(|| serde_json::json!([]));
        }
    }

    let manifest: ProjectManifest = serde_json::from_value(val).map_err(|err| {
        AppErrorPayload::new(
            "MANIFEST_SCHEMA_INVALID",
            "The project manifest is missing required fields.",
            format!("Deserialization error in {}: {}", path.display(), err),
            "Create a new project or verify the manifest structure.",
            false,
        )
    })?;

    Ok((manifest, migrated_from, get_file_mtime_ms(path)))
}

/// Validates and fingerprints a file or directory without executing or altering it.
pub fn build_input_ref(raw_path: &str) -> Result<ProjectInputRef, AppErrorPayload> {
    let inspected = validate_and_inspect_path(raw_path)?;
    let path = Path::new(&inspected.normalized_path);

    let fingerprint_sha256 = if inspected.is_directory {
        None
    } else {
        Some(compute_file_sha256(path)?)
    };
    let modified_at = get_file_modified_utc(path);

    Ok(ProjectInputRef {
        id: format!("inp-{}", &Uuid::new_v4().to_string()[..8]),
        original_path: inspected.original_path,
        normalized_path: inspected.normalized_path,
        file_name: inspected.file_name,
        extension: inspected.extension,
        input_kind: inspected.input_kind,
        is_directory: inspected.is_directory,
        size_bytes: inspected.size_bytes,
        read_only: inspected.read_only,
        fingerprint_sha256,
        modified_at,
        imported_at: Utc::now(),
        status: InputSyncStatus::Ok,
        warnings: inspected.warnings,
        exceeds_rea_260_limit: inspected.exceeds_rea_260_limit,
    })
}

/// Verifies every project input against disk to detect missing or modified inputs across sessions.
pub fn verify_manifest_inputs(manifest: &mut ProjectManifest) -> (usize, usize) {
    let mut changed_count = 0usize;
    let mut missing_count = 0usize;

    for input in &mut manifest.inputs {
        let path = Path::new(&input.normalized_path);
        match fs::metadata(path) {
            Err(_) => {
                input.status = InputSyncStatus::Missing;
                missing_count += 1;
            }
            Ok(meta) => {
                if input.is_directory {
                    if meta.is_dir() {
                        input.status = InputSyncStatus::Ok;
                    } else {
                        input.status = InputSyncStatus::Changed;
                        changed_count += 1;
                    }
                } else if !meta.is_file() {
                    input.status = InputSyncStatus::Changed;
                    changed_count += 1;
                } else {
                    match compute_file_sha256(path) {
                        Ok(current_hash) => {
                            if input.fingerprint_sha256.as_deref() == Some(current_hash.as_str()) {
                                input.status = InputSyncStatus::Ok;
                            } else {
                                input.status = InputSyncStatus::Changed;
                                input.size_bytes = Some(meta.len());
                                changed_count += 1;
                            }
                        }
                        Err(_) => {
                            input.status = InputSyncStatus::Missing;
                            missing_count += 1;
                        }
                    }
                }
            }
        }
    }
    (changed_count, missing_count)
}

pub fn derive_workflows_and_next_action(manifest: &ProjectManifest) -> (Vec<String>, String) {
    let mut workflows = Vec::new();
    let has_binary = manifest.inputs.iter().any(|i| {
        matches!(
            i.input_kind,
            ImportInputKind::ExecutablePe | ImportInputKind::LibraryDll
        )
    });
    let has_dir = manifest.inputs.iter().any(|i| i.is_directory);
    let has_dev = manifest
        .inputs
        .iter()
        .any(|i| i.input_kind == ImportInputKind::DevelopmentProjectFile);

    if !manifest.inputs.is_empty() {
        workflows.push("File Information & SHA-256 Integrity Check".to_string());
    }
    if has_dir {
        workflows.push("Asynchronous Application Directory Inventory".to_string());
    }
    if has_binary {
        workflows.push("PE Signature & Packer Detection (DIE — Phase 4)".to_string());
        workflows.push("PE Dependency Inspection (REA V2 — Phase 4)".to_string());
        workflows.push(
            "Gated Static Analysis & Provenance Verification (REA + Ghidra — Phase 4)".to_string(),
        );
        workflows.push("Isolated Behavioral Verification (Windows Sandbox — Phase 5)".to_string());
    }
    if has_dev {
        workflows.push("Source & Configuration Artifact Inspection".to_string());
        workflows.push("Build Verification Pipeline (Phase 4)".to_string());
    }

    let missing = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Missing)
        .count();
    let changed = manifest
        .inputs
        .iter()
        .filter(|i| i.status == InputSyncStatus::Changed)
        .count();

    let next_action = if missing > 0 {
        format!(
            "{missing} imported input(s) could not be found on disk. Use 'Locate Missing Input' in Project Overview."
        )
    } else if changed > 0 {
        format!(
            "{changed} imported file(s) changed on disk since the last session. Review updated SHA-256 fingerprints before analysis."
        )
    } else if manifest.inputs.is_empty() {
        "Import an EXE, DLL, application directory, or development file to populate this workspace."
            .to_string()
    } else if has_binary {
        "All binary inputs verified read-only with SHA-256 fingerprints. Ready for Phase 4 read-only REA inspection."
            .to_string()
    } else if has_dir {
        "Application directory linked. Browse files asynchronously in Project Explorer without modifying source files."
            .to_string()
    } else {
        "Project inputs verified and saved. Inspect files in Project Explorer or Code Viewer."
            .to_string()
    };

    (workflows, next_action)
}

pub fn primary_input_type_label(manifest: &ProjectManifest) -> String {
    match manifest.inputs.first() {
        Some(first) => match first.input_kind {
            ImportInputKind::ExecutablePe => "Windows Executable (EXE)".to_string(),
            ImportInputKind::LibraryDll => "Dynamic Library (DLL)".to_string(),
            ImportInputKind::ApplicationDirectory => "Application Directory".to_string(),
            ImportInputKind::DevelopmentProjectFile => "Development Project".to_string(),
            ImportInputKind::AntibitsProject => "Antibits Project".to_string(),
            ImportInputKind::OtherFile => "File Workspace".to_string(),
        },
        None => "Empty Project".to_string(),
    }
}

pub fn into_loaded_project(
    manifest: ProjectManifest,
    manifest_path: &Path,
    disk_mtime_ms: Option<u64>,
    changed_input_count: usize,
    missing_input_count: usize,
    migrated_from_version: Option<u32>,
) -> LoadedProject {
    let (recommended_workflows, recommended_next_action) =
        derive_workflows_and_next_action(&manifest);

    LoadedProject {
        manifest,
        manifest_path: manifest_path.to_string_lossy().to_string(),
        disk_mtime_ms,
        changed_input_count,
        missing_input_count,
        recommended_workflows,
        recommended_next_action,
        migrated_from_version,
    }
}
