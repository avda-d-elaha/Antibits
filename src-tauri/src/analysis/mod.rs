pub mod hex_strings;
pub mod math;
pub mod pe_parser;
pub mod types;

use crate::analysis::math::{
    byte_histogram_cosine, compute_minhash_signature, compute_statistical_report, minhash_jaccard,
    prefix_byte_match_ratio, round4, set_jaccard_similarity,
};
use crate::analysis::pe_parser::parse_pe_structure;
use crate::analysis::types::{BinaryMathReport, BinarySimilarityReport, SectionEntropyDelta};
use crate::dependencies::acquisition::check_windows_authenticode;
use crate::diagnostics::AppErrorPayload;
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

const MAX_ANALYSIS_BYTES: u64 = 64 * 1024 * 1024; // 64 MB memory cap

/// Performs complete pure-Rust read-only mathematical & PE structure analysis of a file.
/// Never executes or modifies the target binary.
pub fn analyze_binary_file(path: &Path) -> Result<BinaryMathReport, AppErrorPayload> {
    let timer = Instant::now();
    let (bytes, file_size, sha256, truncated) = read_bounded_with_full_sha256(path)?;

    let magic_signature = classify_magic_bytes(&bytes);
    let statistics = compute_statistical_report(&bytes);
    let authenticode_status = if bytes.len() >= 2 && &bytes[0..2] == b"MZ" {
        check_windows_authenticode(&path.to_string_lossy())
    } else {
        None
    };
    let pe = parse_pe_structure(&bytes, file_size, authenticode_status);

    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());

    Ok(BinaryMathReport {
        file_path: path.to_string_lossy().to_string(),
        file_name,
        file_size,
        analyzed_bytes: bytes.len() as u64,
        truncated_for_analysis: truncated,
        sha256,
        magic_signature,
        statistics,
        pe,
        analysis_duration_ms: timer.elapsed().as_millis() as u64,
        analyzed_at: Utc::now(),
    })
}

/// Computes structural & mathematical similarity between two binaries (MinHash k-gram Jaccard,
/// 256-dim byte Cosine similarity, per-section entropy deltas, and PE import/export overlap).
pub fn compare_binary_files(
    path_a: &Path,
    path_b: &Path,
) -> Result<BinarySimilarityReport, AppErrorPayload> {
    let timer = Instant::now();
    let (bytes_a, size_a, sha256_a, _) = read_bounded_with_full_sha256(path_a)?;
    let (bytes_b, size_b, sha256_b, _) = read_bounded_with_full_sha256(path_b)?;

    let exact_identical = sha256_a == sha256_b && size_a == size_b;
    let sig_a = compute_minhash_signature(&bytes_a);
    let sig_b = compute_minhash_signature(&bytes_b);
    let minhash_sim = if exact_identical {
        1.0
    } else {
        minhash_jaccard(&sig_a, &sig_b)
    };
    let cosine_sim = if exact_identical {
        1.0
    } else {
        byte_histogram_cosine(&bytes_a, &bytes_b)
    };
    let prefix_ratio = prefix_byte_match_ratio(&bytes_a, &bytes_b);

    let stat_a = compute_statistical_report(&bytes_a);
    let stat_b = compute_statistical_report(&bytes_b);
    let entropy_delta = round4(stat_b.shannon_entropy - stat_a.shannon_entropy);

    let pe_a = parse_pe_structure(&bytes_a, size_a, None);
    let pe_b = parse_pe_structure(&bytes_b, size_b, None);

    type SectionStatsPair = (Option<(f64, u32)>, Option<(f64, u32)>);
    let mut section_map: BTreeMap<String, SectionStatsPair> = BTreeMap::new();
    if let Some(ref pa) = pe_a {
        for sec in &pa.sections {
            section_map.entry(sec.name.clone()).or_default().0 = Some((sec.entropy, sec.raw_size));
        }
    }
    if let Some(ref pb) = pe_b {
        for sec in &pb.sections {
            section_map.entry(sec.name.clone()).or_default().1 = Some((sec.entropy, sec.raw_size));
        }
    }

    let section_deltas: Vec<SectionEntropyDelta> = section_map
        .into_iter()
        .map(|(name, (a, b))| SectionEntropyDelta {
            section_name: name,
            entropy_a: a.map(|x| x.0),
            entropy_b: b.map(|x| x.0),
            delta: match (a, b) {
                (Some((ea, _)), Some((eb, _))) => Some(round4(eb - ea)),
                _ => None,
            },
            raw_size_a: a.map(|x| x.1),
            raw_size_b: b.map(|x| x.1),
        })
        .collect();

    let import_jaccard = match (&pe_a, &pe_b) {
        (Some(pa), Some(pb)) => {
            let imp_a: Vec<String> = pa
                .imports
                .iter()
                .flat_map(|d| {
                    d.functions
                        .iter()
                        .map(move |f| format!("{}:{}", d.dll_name.to_ascii_lowercase(), f))
                })
                .collect();
            let imp_b: Vec<String> = pb
                .imports
                .iter()
                .flat_map(|d| {
                    d.functions
                        .iter()
                        .map(move |f| format!("{}:{}", d.dll_name.to_ascii_lowercase(), f))
                })
                .collect();
            set_jaccard_similarity(&imp_a, &imp_b)
        }
        _ => None,
    };

    let export_jaccard = match (&pe_a, &pe_b) {
        (Some(pa), Some(pb)) => set_jaccard_similarity(&pa.exports, &pb.exports),
        _ => None,
    };

    let verdict = if exact_identical {
        "Bit-for-bit identical (SHA-256 match)".to_string()
    } else if minhash_sim >= 0.85 {
        "Very high structural similarity (likely minor patch or rebuild)".to_string()
    } else if minhash_sim >= 0.45 || cosine_sim >= 0.92 {
        "Moderate structural overlap (shared libraries, toolchain, or variant build)".to_string()
    } else {
        "Structurally distinct binaries".to_string()
    };

    Ok(BinarySimilarityReport {
        path_a: path_a.to_string_lossy().to_string(),
        path_b: path_b.to_string_lossy().to_string(),
        size_a,
        size_b,
        sha256_a,
        sha256_b,
        exact_identical,
        minhash_jaccard_similarity: minhash_sim,
        byte_cosine_similarity: cosine_sim,
        prefix_byte_match_ratio: prefix_ratio,
        entropy_delta,
        import_jaccard_similarity: import_jaccard,
        export_jaccard_similarity: export_jaccard,
        section_deltas,
        verdict,
        duration_ms: timer.elapsed().as_millis() as u64,
    })
}

fn read_bounded_with_full_sha256(
    path: &Path,
) -> Result<(Vec<u8>, u64, String, bool), AppErrorPayload> {
    let mut file = File::open(path).map_err(|e| {
        AppErrorPayload::new(
            "BINARY_OPEN_FAILED",
            "Could not open target file for offline mathematical analysis.",
            format!("File::open('{}') failed: {e}", path.display()),
            "Confirm the path exists, is not a directory, and your user has read permissions.",
            true,
        )
    })?;
    let meta = file.metadata().map_err(|e| {
        AppErrorPayload::new(
            "BINARY_META_FAILED",
            "Failed inspecting file metadata.",
            e.to_string(),
            "Verify drive access and retry.",
            true,
        )
    })?;
    if meta.is_dir() {
        return Err(AppErrorPayload::new(
            "BINARY_IS_DIRECTORY",
            "Binary mathematical analysis requires a file, not a directory.",
            format!("Target '{}' is a directory.", path.display()),
            "Select an executable, DLL, or individual binary file.",
            false,
        ));
    }

    let file_size = meta.len();
    let mut hasher = Sha256::new();
    let mut analyzed = Vec::with_capacity(file_size.min(4 * 1024 * 1024) as usize);
    let mut buf = [0u8; 65_536];
    let mut truncated = false;

    loop {
        let n = file.read(&mut buf).map_err(|e| {
            AppErrorPayload::new(
                "BINARY_READ_FAILED",
                "Failed reading bytes from target file.",
                e.to_string(),
                "Check disk health and retry.",
                true,
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        let remaining = (MAX_ANALYSIS_BYTES as usize).saturating_sub(analyzed.len());
        if remaining > 0 {
            let take = n.min(remaining);
            analyzed.extend_from_slice(&buf[..take]);
            if take < n {
                truncated = true;
            }
        } else {
            truncated = true;
        }
    }

    let digest = hasher.finalize();
    let sha256: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    Ok((analyzed, file_size, sha256, truncated))
}

fn classify_magic_bytes(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && &bytes[0..2] == b"MZ" {
        "Windows PE / DOS Executable (MZ)".to_string()
    } else if bytes.len() >= 4 && &bytes[0..4] == b"\x7FELF" {
        "Linux ELF Binary (0x7F ELF)".to_string()
    } else if bytes.len() >= 4 && &bytes[0..4] == b"PK\x03\x04" {
        "ZIP / Archive Container (PK)".to_string()
    } else if bytes.len() >= 4 && &bytes[0..4] == b"%PDF" {
        "PDF Document (%PDF)".to_string()
    } else if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1A\n" {
        "PNG Image".to_string()
    } else if bytes.len() >= 16 && &bytes[0..16] == b"SQLite format 3\0" {
        "SQLite 3 Database".to_string()
    } else if bytes.is_empty() {
        "Empty File (0 bytes)".to_string()
    } else {
        let printable = bytes
            .iter()
            .take(512)
            .filter(|&&b| (0x20..=0x7E).contains(&b) || b == b'\n' || b == b'\r' || b == b'\t')
            .count();
        let sample_len = bytes.len().min(512);
        if sample_len > 0 && printable * 100 / sample_len >= 90 {
            "UTF-8 / ASCII Text".to_string()
        } else {
            "Opaque Binary Data".to_string()
        }
    }
}
