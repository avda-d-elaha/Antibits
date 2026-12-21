use crate::analysis::hex_strings::{extract_printable_strings, read_hex_page};
use crate::analysis::types::{
    BinaryMathReport, BinarySimilarityReport, ExtractedStringsResponse, HexPageResponse,
};
use crate::analysis::{analyze_binary_file, compare_binary_files};
use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::logging::LogLevel;
use crate::security::validate_and_inspect_path;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn analyze_binary_math(
    path: String,
    state: State<'_, AppState>,
) -> Result<BinaryMathReport, AppErrorPayload> {
    let inspected = validate_and_inspect_path(&path)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "BINARY_IS_DIRECTORY",
            "Mathematical binary inspection applies to individual files, not folders.",
            format!("Path '{}' is a directory.", inspected.normalized_path),
            "Select an executable (.exe), library (.dll), or binary file.",
            false,
        ));
    }

    let target = PathBuf::from(inspected.normalized_path);
    let report = tokio::task::spawn_blocking(move || analyze_binary_file(&target))
        .await
        .map_err(|e| {
            AppErrorPayload::new(
                "ANALYSIS_JOIN_FAILED",
                "Binary analysis worker terminated unexpectedly.",
                e.to_string(),
                "Retry analyzing the file.",
                true,
            )
        })??;

    let _ = state.db.append_audit_chain_event(
        "analysis",
        "binary_math_inspect",
        &serde_json::json!({
            "fileName": report.file_name,
            "sha256": report.sha256,
            "entropy": report.statistics.shannon_entropy,
            "isPe": report.pe.as_ref().map(|p| p.is_pe).unwrap_or(false),
        }),
    );

    state.logs.push(
        LogLevel::Info,
        "analysis",
        format!(
            "Offline binary math completed for '{}' ({} bytes, H={:.3}, χ²={:.1}, {} ms).",
            report.file_name,
            report.file_size,
            report.statistics.shannon_entropy,
            report.statistics.chi_square,
            report.analysis_duration_ms
        ),
        None,
    );

    Ok(report)
}

#[tauri::command]
pub async fn compare_binaries_math(
    path_a: String,
    path_b: String,
    state: State<'_, AppState>,
) -> Result<BinarySimilarityReport, AppErrorPayload> {
    let insp_a = validate_and_inspect_path(&path_a)?;
    let insp_b = validate_and_inspect_path(&path_b)?;
    if insp_a.is_directory || insp_b.is_directory {
        return Err(AppErrorPayload::new(
            "COMPARE_REQUIRES_FILES",
            "Binary comparison requires two individual files.",
            "One or both selected paths are directories.",
            "Choose two files (e.g., original.dll and candidate.dll).",
            false,
        ));
    }

    let pa = PathBuf::from(insp_a.normalized_path);
    let pb = PathBuf::from(insp_b.normalized_path);
    let report = tokio::task::spawn_blocking(move || compare_binary_files(&pa, &pb))
        .await
        .map_err(|e| {
            AppErrorPayload::new(
                "COMPARE_JOIN_FAILED",
                "Binary comparison worker terminated unexpectedly.",
                e.to_string(),
                "Retry comparison.",
                true,
            )
        })??;

    let _ = state.db.append_audit_chain_event(
        "analysis",
        "binary_math_compare",
        &serde_json::json!({
            "sha256A": report.sha256_a,
            "sha256B": report.sha256_b,
            "minhashJaccard": report.minhash_jaccard_similarity,
            "byteCosine": report.byte_cosine_similarity,
        }),
    );

    state.logs.push(
        LogLevel::Info,
        "analysis",
        format!(
            "Compared binaries: MinHash Jaccard {:.1}%, Byte Cosine {:.1}% ({} ms).",
            report.minhash_jaccard_similarity * 100.0,
            report.byte_cosine_similarity * 100.0,
            report.duration_ms
        ),
        None,
    );

    Ok(report)
}

#[tauri::command]
pub async fn read_binary_hex_page(
    path: String,
    offset: u64,
    page_size: Option<usize>,
) -> Result<HexPageResponse, AppErrorPayload> {
    let inspected = validate_and_inspect_path(&path)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "HEX_IS_DIRECTORY",
            "Hex inspection requires a file path.",
            format!("Path '{}' is a directory.", inspected.normalized_path),
            "Select a binary or text file.",
            false,
        ));
    }
    let target = PathBuf::from(inspected.normalized_path);
    let size = page_size.unwrap_or(512);
    tokio::task::spawn_blocking(move || read_hex_page(&target, offset, size))
        .await
        .map_err(|e| {
            AppErrorPayload::new(
                "HEX_JOIN_FAILED",
                "Hex page reader terminated unexpectedly.",
                e.to_string(),
                "Retry reading hex page.",
                true,
            )
        })?
}

#[tauri::command]
pub async fn extract_binary_strings(
    path: String,
    min_length: Option<usize>,
    filter: Option<String>,
    max_items: Option<usize>,
) -> Result<ExtractedStringsResponse, AppErrorPayload> {
    let inspected = validate_and_inspect_path(&path)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "STRINGS_IS_DIRECTORY",
            "String extraction requires a file path.",
            format!("Path '{}' is a directory.", inspected.normalized_path),
            "Select a binary file.",
            false,
        ));
    }
    let target = PathBuf::from(inspected.normalized_path);
    let min_len = min_length.unwrap_or(5);
    let cap = max_items.unwrap_or(200);
    tokio::task::spawn_blocking(move || {
        extract_printable_strings(&target, min_len, filter.as_deref(), cap)
    })
    .await
    .map_err(|e| {
        AppErrorPayload::new(
            "STRINGS_JOIN_FAILED",
            "String extraction task terminated unexpectedly.",
            e.to_string(),
            "Retry string extraction.",
            true,
        )
    })?
}
