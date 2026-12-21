use crate::analysis::types::{
    ExtractedStringItem, ExtractedStringsResponse, HexLine, HexPageResponse,
};
use crate::diagnostics::AppErrorPayload;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAX_HEX_PAGE_SIZE: usize = 4096;
const MAX_STRING_SCAN_BYTES: u64 = 16 * 1024 * 1024; // 16 MB bounded scan
const MAX_RETURNED_STRINGS: usize = 500;
const MAX_SINGLE_STRING_LEN: usize = 256;

/// Reads a single bounded page (up to 4 KB) from a file using `Seek`, producing classic 16-byte
/// aligned Hex + ASCII rows without ever loading full binaries into memory.
pub fn read_hex_page(
    path: &Path,
    offset: u64,
    requested_page_size: usize,
) -> Result<HexPageResponse, AppErrorPayload> {
    let mut file = File::open(path).map_err(|e| {
        AppErrorPayload::new(
            "HEX_OPEN_FAILED",
            "Could not open file for read-only hex inspection.",
            format!("File::open('{}') failed: {e}", path.display()),
            "Verify the file still exists and your user account has read access.",
            true,
        )
    })?;
    let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let page_size = requested_page_size.clamp(64, MAX_HEX_PAGE_SIZE);
    let safe_offset = offset.min(file_size);

    file.seek(SeekFrom::Start(safe_offset)).map_err(|e| {
        AppErrorPayload::new(
            "HEX_SEEK_FAILED",
            "Failed seeking to requested byte offset.",
            e.to_string(),
            "Enter an offset within the file size.",
            true,
        )
    })?;

    let mut buf = vec![0u8; page_size];
    let mut total_read = 0usize;
    while total_read < page_size {
        match file.read(&mut buf[total_read..]) {
            Ok(0) => break,
            Ok(n) => total_read += n,
            Err(e) => {
                return Err(AppErrorPayload::new(
                    "HEX_READ_FAILED",
                    "Failed reading hex page from file.",
                    e.to_string(),
                    "Check disk access and retry.",
                    true,
                ));
            }
        }
    }
    buf.truncate(total_read);

    let mut lines = Vec::with_capacity(total_read.div_ceil(16));
    for (row_idx, chunk) in buf.chunks(16).enumerate() {
        let row_offset = safe_offset + (row_idx as u64) * 16;
        let mut hex_bytes = String::with_capacity(49);
        let mut ascii = String::with_capacity(16);
        for (col, &b) in chunk.iter().enumerate() {
            if col > 0 {
                hex_bytes.push(' ');
                if col == 8 {
                    hex_bytes.push(' ');
                }
            }
            hex_bytes.push_str(&format!("{b:02X}"));
            ascii.push(if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '.'
            });
        }
        lines.push(HexLine {
            offset: row_offset,
            hex_bytes,
            ascii,
        });
    }

    Ok(HexPageResponse {
        file_path: path.to_string_lossy().to_string(),
        file_size,
        offset: safe_offset,
        page_size,
        bytes_read: total_read,
        lines,
    })
}

/// Extracts bounded printable ASCII and UTF-16LE strings with exact file offsets and optional
/// case-insensitive substring filter.
pub fn extract_printable_strings(
    path: &Path,
    min_length: usize,
    filter: Option<&str>,
    max_items: usize,
) -> Result<ExtractedStringsResponse, AppErrorPayload> {
    let mut file = File::open(path).map_err(|e| {
        AppErrorPayload::new(
            "STRINGS_OPEN_FAILED",
            "Could not open file for read-only string extraction.",
            format!("File::open('{}') failed: {e}", path.display()),
            "Verify file permissions and retry.",
            true,
        )
    })?;
    let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
    let scan_limit = file_size.min(MAX_STRING_SCAN_BYTES);
    let truncated = file_size > MAX_STRING_SCAN_BYTES;

    let mut data = Vec::with_capacity(scan_limit.min(4 * 1024 * 1024) as usize);
    std::io::Read::by_ref(&mut file)
        .take(scan_limit)
        .read_to_end(&mut data)
        .map_err(|e| {
            AppErrorPayload::new(
                "STRINGS_READ_FAILED",
                "Failed reading binary bytes for string extraction.",
                e.to_string(),
                "Check file accessibility and retry.",
                true,
            )
        })?;

    let min_len = min_length.clamp(4, 64);
    let limit = max_items.clamp(10, MAX_RETURNED_STRINGS);
    let filter_lower = filter
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut items = Vec::new();
    let mut total_matched = 0usize;

    // 1. Printable ASCII pass
    let mut i = 0usize;
    while i < data.len() {
        if is_printable_ascii(data[i]) {
            let start = i;
            while i < data.len() && is_printable_ascii(data[i]) {
                i += 1;
            }
            let len = i - start;
            if len >= min_len {
                let slice_end = start + len.min(MAX_SINGLE_STRING_LEN);
                let val = String::from_utf8_lossy(&data[start..slice_end]).to_string();
                let matches = filter_lower
                    .as_deref()
                    .map(|q| val.to_ascii_lowercase().contains(q))
                    .unwrap_or(true);
                if matches {
                    total_matched += 1;
                    if items.len() < limit {
                        items.push(ExtractedStringItem {
                            offset: start as u64,
                            encoding: "ASCII".to_string(),
                            value: val,
                        });
                    }
                }
            }
        } else {
            i += 1;
        }
    }

    // 2. Printable UTF-16LE pass (common in Windows PE resources & APIs)
    let mut j = 0usize;
    while j + 1 < data.len() {
        if is_printable_ascii(data[j]) && data[j + 1] == 0 {
            let start = j;
            let mut chars = Vec::new();
            while j + 1 < data.len() && is_printable_ascii(data[j]) && data[j + 1] == 0 {
                if chars.len() < MAX_SINGLE_STRING_LEN {
                    chars.push(data[j] as char);
                }
                j += 2;
            }
            if chars.len() >= min_len {
                let val: String = chars.into_iter().collect();
                let matches = filter_lower
                    .as_deref()
                    .map(|q| val.to_ascii_lowercase().contains(q))
                    .unwrap_or(true);
                if matches {
                    total_matched += 1;
                    if items.len() < limit {
                        items.push(ExtractedStringItem {
                            offset: start as u64,
                            encoding: "UTF-16LE".to_string(),
                            value: val,
                        });
                    }
                }
            }
        } else {
            j += 1;
        }
    }

    items.sort_by_key(|it| it.offset);

    Ok(ExtractedStringsResponse {
        file_path: path.to_string_lossy().to_string(),
        min_length: min_len,
        scanned_bytes: data.len() as u64,
        truncated,
        total_matched,
        items,
    })
}

fn is_printable_ascii(b: u8) -> bool {
    (0x20..=0x7E).contains(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn reads_paginated_hex_and_extracts_ascii_plus_utf16le_strings() {
        let mut f = NamedTempFile::new().unwrap();
        let mut blob = Vec::new();
        blob.extend_from_slice(b"\x00\x01\x02AntibitsOfflineMath\x00\x00");
        // UTF-16LE "WinKernel"
        for ch in "WinKernel".chars() {
            blob.push(ch as u8);
            blob.push(0);
        }
        blob.extend_from_slice(&[0u8; 32]);
        f.write_all(&blob).unwrap();

        let hex = read_hex_page(f.path(), 0, 64).unwrap();
        assert_eq!(hex.bytes_read, 64);
        assert_eq!(hex.lines.len(), 4);
        assert!(hex.lines[0].ascii.contains("Antibits"));

        let strings = extract_printable_strings(f.path(), 6, None, 50).unwrap();
        assert!(strings
            .items
            .iter()
            .any(|s| s.encoding == "ASCII" && s.value == "AntibitsOfflineMath"));
        assert!(strings
            .items
            .iter()
            .any(|s| s.encoding == "UTF-16LE" && s.value == "WinKernel"));
    }
}
