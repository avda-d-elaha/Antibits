pub mod dpapi;
pub mod single_instance;

use crate::diagnostics::AppErrorPayload;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Matches existing REA controller.py Windows path length constraint for advisory checks.
pub const REA_LEGACY_MAX_PATH: usize = 260;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportInputKind {
    ExecutablePe,
    LibraryDll,
    AntibitsProject,
    ApplicationDirectory,
    DevelopmentProjectFile,
    OtherFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PathInspectionResult {
    pub original_path: String,
    pub normalized_path: String,
    pub file_name: String,
    pub extension: Option<String>,
    pub input_kind: ImportInputKind,
    pub is_directory: bool,
    pub size_bytes: Option<u64>,
    pub read_only: bool,
    pub is_empty_directory: Option<bool>,
    pub exceeds_rea_260_limit: bool,
    pub warnings: Vec<String>,
    pub safe_non_executed: bool,
    pub recommended_next_action: String,
}

/// Validates and performs read-only metadata inspection on a user-provided path.
/// Never executes binaries, modifies files, or enumerates deep directory trees synchronously.
pub fn validate_and_inspect_path(raw_path: &str) -> Result<PathInspectionResult, AppErrorPayload> {
    let trimmed = raw_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppErrorPayload::new(
            "PATH_EMPTY",
            "Please provide a file or folder path to inspect.",
            "Received empty path input.",
            "Select a file or directory using Browse, drag-and-drop, or enter an absolute path.",
            false,
        ));
    }

    if trimmed.contains('\0') || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppErrorPayload::new(
            "PATH_INVALID_CHARS",
            "The provided path contains unsupported control characters.",
            "Input rejected by path sanitizer due to control or null bytes.",
            "Check the path string and remove any non-printable characters.",
            false,
        ));
    }

    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppErrorPayload::new(
            "PATH_NOT_ABSOLUTE",
            "Please enter a full absolute path (for example, D:\\Projects\\App\\sample.dll).",
            format!("Relative path rejected: {trimmed}"),
            "Use the file/folder picker or enter a full drive-qualified path.",
            false,
        ));
    }

    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(AppErrorPayload::new(
                "PATH_TRAVERSAL_REJECTED",
                "Parent directory traversal segments ('..') are not allowed.",
                format!("Rejected traversal segment in path: {trimmed}"),
                "Provide the direct canonical path without '..' segments.",
                false,
            ));
        }
    }

    let metadata = fs::metadata(&path).map_err(|err| {
        let code = match err.kind() {
            std::io::ErrorKind::NotFound => "PATH_NOT_FOUND",
            std::io::ErrorKind::PermissionDenied => "PATH_ACCESS_DENIED",
            _ => "PATH_INSPECTION_FAILED",
        };
        let message = match err.kind() {
            std::io::ErrorKind::NotFound => {
                "The specified file or directory could not be found. Check if the drive is connected."
            }
            std::io::ErrorKind::PermissionDenied => {
                "Access to this path was denied under the current user permissions."
            }
            _ => "Unable to inspect the specified path.",
        };
        AppErrorPayload::new(
            code,
            message,
            format!("fs::metadata failed for '{}': {}", path.display(), err),
            "Verify the path exists, the drive is mounted, and your user account has read access.",
            true,
        )
    })?;

    let is_directory = metadata.is_dir();
    let read_only = metadata.permissions().readonly();
    let size_bytes = if is_directory {
        None
    } else {
        Some(metadata.len())
    };

    // Single-entry non-recursive check for empty directories (zero heavy I/O).
    let is_empty_directory = if is_directory {
        match fs::read_dir(&path) {
            Ok(mut entries) => Some(entries.next().is_none()),
            Err(_) => None,
        }
    } else {
        None
    };

    let normalized_path = path.to_string_lossy().to_string();
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| normalized_path.clone());

    let extension = if is_directory {
        None
    } else {
        path.extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
    };

    let input_kind = classify_input(&path, is_directory, extension.as_deref());
    let exceeds_rea_260_limit = normalized_path.len() > REA_LEGACY_MAX_PATH;

    let mut warnings = Vec::new();
    if read_only {
        warnings.push(
            "Location is read-only. Antibits will preserve original files and store project metadata separately."
                .to_string(),
        );
    }
    if is_empty_directory == Some(true) {
        warnings.push("Selected directory is currently empty.".to_string());
    }
    if exceeds_rea_260_limit {
        warnings.push(format!(
            "Path length ({}) exceeds REA controller's 260-character Windows path validation limit.",
            normalized_path.len()
        ));
    }

    let recommended_next_action = match input_kind {
        ImportInputKind::ExecutablePe | ImportInputKind::LibraryDll => {
            "Inspect binary structure, Shannon entropy & PE mitigations offline, or create a project for read-only REA analysis."
                .to_string()
        }
        ImportInputKind::AntibitsProject => {
            "Valid .antibits manifest detected. Open directly to restore project inputs, artifacts, and checkpoints."
                .to_string()
        }
        ImportInputKind::ApplicationDirectory => {
            "Application directory verified. Create a project to run asynchronous inventory, search, and safe static analysis."
                .to_string()
        }
        ImportInputKind::DevelopmentProjectFile => {
            "Development project file recognized. Open in Code Viewer or attach to an Antibits project."
                .to_string()
        }
        ImportInputKind::OtherFile => {
            "File verified as readable. Supported primary inputs are EXE, DLL, application folders, and .antibits projects."
                .to_string()
        }
    };

    Ok(PathInspectionResult {
        original_path: raw_path.to_string(),
        normalized_path,
        file_name,
        extension,
        input_kind,
        is_directory,
        size_bytes,
        read_only,
        is_empty_directory,
        exceeds_rea_260_limit,
        warnings,
        safe_non_executed: true,
        recommended_next_action,
    })
}

fn classify_input(path: &Path, is_directory: bool, ext: Option<&str>) -> ImportInputKind {
    if is_directory {
        return ImportInputKind::ApplicationDirectory;
    }

    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "cargo.toml" | "package.json" | "cmakelists.txt" | "makefile" | "pyproject.toml"
        ) {
            return ImportInputKind::DevelopmentProjectFile;
        }
    }

    match ext {
        Some("exe") => ImportInputKind::ExecutablePe,
        Some("dll") => ImportInputKind::LibraryDll,
        Some("antibits") => ImportInputKind::AntibitsProject,
        Some("sln" | "csproj" | "vcxproj" | "rs" | "ts" | "tsx" | "py" | "c" | "cpp" | "h") => {
            ImportInputKind::DevelopmentProjectFile
        }
        _ => ImportInputKind::OtherFile,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::tempdir;

    #[test]
    fn rejects_empty_and_relative_and_traversal_paths() {
        assert_eq!(
            validate_and_inspect_path("   ").unwrap_err().code,
            "PATH_EMPTY"
        );
        assert_eq!(
            validate_and_inspect_path("relative\\file.dll")
                .unwrap_err()
                .code,
            "PATH_NOT_ABSOLUTE"
        );
        let dir = tempdir().unwrap();
        let traversal = format!("{}\\..\\secret.dll", dir.path().display());
        assert_eq!(
            validate_and_inspect_path(&traversal).unwrap_err().code,
            "PATH_TRAVERSAL_REJECTED"
        );
    }

    #[test]
    fn inspects_files_with_spaces_and_unicode_without_executing() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("sample app — тест.dll");
        File::create(&file_path).unwrap();

        let res = validate_and_inspect_path(&file_path.to_string_lossy()).unwrap();
        assert_eq!(res.input_kind, ImportInputKind::LibraryDll);
        assert!(res.safe_non_executed);
        assert!(!res.is_directory);
        assert_eq!(res.size_bytes, Some(0));
    }

    #[test]
    fn inspects_empty_directory_safely() {
        let dir = tempdir().unwrap();
        let res = validate_and_inspect_path(&dir.path().to_string_lossy()).unwrap();
        assert_eq!(res.input_kind, ImportInputKind::ApplicationDirectory);
        assert_eq!(res.is_empty_directory, Some(true));
        assert!(res.warnings.iter().any(|w| w.contains("empty")));
    }
}
