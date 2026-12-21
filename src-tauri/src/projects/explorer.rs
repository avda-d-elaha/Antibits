use crate::diagnostics::AppErrorPayload;
use crate::projects::types::{DirectoryEnumerationResult, DirectoryTreeEntry, SafeTextPreview};
use crate::security::validate_and_inspect_path;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const DEFAULT_MAX_DEPTH: usize = 3;
const DEFAULT_MAX_ENTRIES: usize = 500;
const HARD_MAX_ENTRIES: usize = 2000;
const MAX_TEXT_PREVIEW_BYTES: usize = 262_144;

/// Cancellable, depth-bounded, entry-bounded asynchronous directory enumerator.
/// Never follows symlinks into loops and never loads unbounded trees into UI memory.
pub fn enumerate_directory_bounded(
    raw_root: &str,
    max_depth: Option<usize>,
    max_entries: Option<usize>,
    cancel: &AtomicBool,
) -> Result<DirectoryEnumerationResult, AppErrorPayload> {
    let inspected = validate_and_inspect_path(raw_root)?;
    if !inspected.is_directory {
        return Err(AppErrorPayload::new(
            "DIR_ENUM_NOT_DIRECTORY",
            "The selected path is a file, not a directory.",
            format!(
                "Cannot enumerate non-directory: {}",
                inspected.normalized_path
            ),
            "Select a folder to explore its directory tree.",
            false,
        ));
    }

    let depth_limit = max_depth.unwrap_or(DEFAULT_MAX_DEPTH).min(8);
    let entry_limit = max_entries
        .unwrap_or(DEFAULT_MAX_ENTRIES)
        .clamp(10, HARD_MAX_ENTRIES);

    let root = PathBuf::from(&inspected.normalized_path);
    let mut entries = Vec::new();
    let mut queue: VecDeque<(PathBuf, usize)> = VecDeque::new();
    queue.push_back((root, 0));

    let mut truncated = false;
    let mut cancelled = false;
    let mut total_visited = 0usize;

    while let Some((dir_path, depth)) = queue.pop_front() {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        if depth >= depth_limit {
            continue;
        }

        let Ok(read_dir) = fs::read_dir(&dir_path) else {
            continue;
        };

        let mut children: Vec<PathBuf> = read_dir.flatten().map(|e| e.path()).collect();
        children.sort_by(|a, b| {
            let a_dir = a.is_dir();
            let b_dir = b.is_dir();
            b_dir.cmp(&a_dir).then_with(|| {
                let a_name = a
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                let b_name = b
                    .file_name()
                    .map(|n| n.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                a_name.cmp(&b_name)
            })
        });

        for child in children {
            if cancel.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }
            total_visited += 1;
            if entries.len() >= entry_limit {
                truncated = true;
                break;
            }

            // Use symlink_metadata to avoid traversing cyclic symlinks/junctions
            let Ok(meta) = fs::symlink_metadata(&child) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }

            let is_directory = meta.is_dir();
            let name = child
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| child.to_string_lossy().to_string());
            let extension = if is_directory {
                None
            } else {
                child
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
            };

            entries.push(DirectoryTreeEntry {
                name,
                path: child.to_string_lossy().to_string(),
                is_directory,
                size_bytes: if is_directory { None } else { Some(meta.len()) },
                extension,
                read_only: meta.permissions().readonly(),
                depth: depth + 1,
            });

            if is_directory && depth + 1 < depth_limit {
                queue.push_back((child, depth + 1));
            }
        }

        if cancelled || truncated {
            break;
        }
    }

    Ok(DirectoryEnumerationResult {
        root_path: inspected.normalized_path,
        entries,
        truncated,
        cancelled,
        total_visited,
        limit: entry_limit,
    })
}

/// Read-only bounded UTF-8 text preview (refuses binary files and caps reads at 256 KB).
pub fn read_safe_text_preview(raw_path: &str) -> Result<SafeTextPreview, AppErrorPayload> {
    let inspected = validate_and_inspect_path(raw_path)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "TEXT_PREVIEW_IS_DIR",
            "Cannot open a directory in the text viewer.",
            format!(
                "Directory passed to text preview: {}",
                inspected.normalized_path
            ),
            "Select an individual text, JSON, source, or report file.",
            false,
        ));
    }

    let path = Path::new(&inspected.normalized_path);
    let file = File::open(path).map_err(|err| {
        AppErrorPayload::new(
            "TEXT_PREVIEW_OPEN_FAILED",
            "Could not open file for read-only inspection.",
            format!("File::open({}) failed: {}", path.display(), err),
            "Verify read permissions and file availability.",
            true,
        )
    })?;

    let size_bytes = inspected.size_bytes.unwrap_or(0);
    let to_read = (size_bytes as usize).min(MAX_TEXT_PREVIEW_BYTES);
    let mut bytes = Vec::with_capacity(to_read);
    file.take(MAX_TEXT_PREVIEW_BYTES as u64)
        .read_to_end(&mut bytes)
        .map_err(|err| {
            AppErrorPayload::new(
                "TEXT_PREVIEW_READ_FAILED",
                "Failed reading file contents.",
                err.to_string(),
                "Check drive connectivity and retry.",
                true,
            )
        })?;

    // Guard against loading raw PE/DLL binaries into the text viewer
    let probe_len = bytes.len().min(8192);
    if bytes[..probe_len].contains(&0) {
        return Err(AppErrorPayload::new(
            "TEXT_PREVIEW_BINARY_FILE",
            "This appears to be a binary file and cannot be displayed as plain text.",
            format!(
                "Null bytes detected in first {probe_len} bytes of {}",
                inspected.file_name
            ),
            "Inspect binary metadata and SHA-256 fingerprint in File Information instead.",
            false,
        ));
    }

    let content = String::from_utf8_lossy(&bytes).to_string();
    let line_count = content.lines().count();
    let language_hint = match inspected.extension.as_deref() {
        Some("json" | "antibits") => "json",
        Some("md" | "markdown") => "markdown",
        Some("rs") => "rust",
        Some("ts" | "tsx") => "typescript",
        Some("js" | "jsx" | "mjs") => "javascript",
        Some("py") => "python",
        Some("c" | "h") => "c",
        Some("cpp" | "cc" | "hpp") => "cpp",
        Some("toml") => "toml",
        Some("xml" | "wsb" | "csproj" | "vcxproj") => "xml",
        Some("ps1") => "powershell",
        Some("sh") => "shell",
        _ => "plaintext",
    }
    .to_string();

    Ok(SafeTextPreview {
        path: inspected.normalized_path,
        file_name: inspected.file_name,
        language_hint,
        content,
        line_count,
        size_bytes,
        truncated: size_bytes > MAX_TEXT_PREVIEW_BYTES as u64,
        read_only: true,
    })
}
