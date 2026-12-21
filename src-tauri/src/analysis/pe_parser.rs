use crate::analysis::math::{round4, shannon_entropy};
use crate::analysis::types::{PeImportDll, PeMitigations, PeSectionReport, PeStructureSummary};
use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};

const MAX_SECTIONS: usize = 96;
const MAX_IMPORT_DLLS: usize = 128;
const MAX_IMPORTS_PER_DLL: usize = 128;
const MAX_EXPORTS: usize = 256;

/// Zero-unsafe, strictly bounds-checked PE32 / PE32+ static structure parser.
/// Handles malformed, truncated, or non-PE inputs gracefully without panicking.
pub fn parse_pe_structure(
    bytes: &[u8],
    full_file_size: u64,
    authenticode_status: Option<String>,
) -> Option<PeStructureSummary> {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return None;
    }

    let e_lfanew = read_u32(bytes, 0x3C)? as usize;
    if e_lfanew.checked_add(24)? > bytes.len() {
        return None;
    }
    if bytes.get(e_lfanew..e_lfanew + 4)? != b"PE\0\0" {
        return None;
    }

    let coff_offset = e_lfanew + 4;
    let machine_raw = read_u16(bytes, coff_offset)?;
    let num_sections = (read_u16(bytes, coff_offset + 2)? as usize).min(MAX_SECTIONS);
    let time_date_stamp = read_u32(bytes, coff_offset + 4)?;
    let size_of_opt_header = read_u16(bytes, coff_offset + 16)? as usize;
    let characteristics = read_u16(bytes, coff_offset + 18)?;

    let opt_offset = coff_offset + 20;
    if size_of_opt_header < 24 || opt_offset.checked_add(size_of_opt_header)? > bytes.len() {
        return None;
    }

    let opt_magic = read_u16(bytes, opt_offset)?;
    let (is_pe64, format_label) = match opt_magic {
        0x010B => (false, "PE32 (32-bit)".to_string()),
        0x020B => (true, "PE32+ (64-bit)".to_string()),
        _ => return None,
    };

    let entry_point_rva = read_u32(bytes, opt_offset + 16).unwrap_or(0);
    let image_base = if is_pe64 {
        read_u64(bytes, opt_offset + 24).unwrap_or(0)
    } else {
        read_u32(bytes, opt_offset + 28).unwrap_or(0) as u64
    };

    let checksum_offset = opt_offset + 64;
    let header_checksum = read_u32(bytes, checksum_offset).unwrap_or(0);
    let computed_checksum = compute_pe_checksum(bytes, checksum_offset);
    let checksum_valid = header_checksum != 0 && header_checksum == computed_checksum;

    let subsystem_raw = read_u16(bytes, opt_offset + 68).unwrap_or(0);
    let dll_chars = read_u16(bytes, opt_offset + 70).unwrap_or(0);

    let data_dirs_offset = if is_pe64 {
        opt_offset + 112
    } else {
        opt_offset + 96
    };
    let num_rva_and_sizes = if is_pe64 {
        read_u32(bytes, opt_offset + 108).unwrap_or(0) as usize
    } else {
        read_u32(bytes, opt_offset + 92).unwrap_or(0) as usize
    }
    .min(16);

    let export_dir = if num_rva_and_sizes > 0 {
        read_data_dir(bytes, data_dirs_offset, 0)
    } else {
        None
    };
    let import_dir = if num_rva_and_sizes > 1 {
        read_data_dir(bytes, data_dirs_offset, 1)
    } else {
        None
    };

    // Parse Section Table
    let section_table_offset = opt_offset + size_of_opt_header;
    let mut sections = Vec::with_capacity(num_sections);
    let mut max_raw_end: u64 = 0;
    let mut global_anomalies = Vec::new();

    for i in 0..num_sections {
        let off = section_table_offset.checked_add(i * 40)?;
        if off + 40 > bytes.len() {
            global_anomalies.push("Section table truncated before declared section count.".into());
            break;
        }
        let name_bytes = &bytes[off..off + 8];
        let name = name_bytes
            .split(|&b| b == 0)
            .next()
            .map(|s| String::from_utf8_lossy(s).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!(".sec{i}"));

        let virtual_size = read_u32(bytes, off + 8).unwrap_or(0);
        let virtual_address = read_u32(bytes, off + 12).unwrap_or(0);
        let raw_size = read_u32(bytes, off + 16).unwrap_or(0);
        let raw_offset = read_u32(bytes, off + 20).unwrap_or(0);
        let sec_chars = read_u32(bytes, off + 36).unwrap_or(0);

        let r = (sec_chars & 0x4000_0000) != 0;
        let w = (sec_chars & 0x8000_0000) != 0;
        let x = (sec_chars & 0x2000_0000) != 0;
        let permissions = format!(
            "{}{}{}",
            if r { 'R' } else { '-' },
            if w { 'W' } else { '-' },
            if x { 'X' } else { '-' }
        );

        let raw_start = raw_offset as usize;
        let raw_end = raw_start.saturating_add(raw_size as usize);
        if raw_size > 0 {
            max_raw_end = max_raw_end.max(raw_end as u64);
        }

        let sec_entropy = if raw_size > 0 && raw_start < bytes.len() {
            let safe_end = raw_end.min(bytes.len());
            round4(shannon_entropy(&bytes[raw_start..safe_end]))
        } else {
            0.0
        };

        let mut sec_anomalies = Vec::new();
        if w && x {
            sec_anomalies.push("Writable + Executable (RWX) section".to_string());
        }
        if sec_entropy >= 7.2 {
            sec_anomalies.push(format!(
                "High entropy ({sec_entropy:.2} bits/byte — packed/encrypted candidate)"
            ));
        }
        if raw_size == 0 && virtual_size > 0 {
            sec_anomalies.push("Zero raw size with non-zero virtual allocation".to_string());
        } else if raw_size > 0
            && (virtual_size as u64) > (raw_size as u64) * 4
            && virtual_size > 8192
        {
            sec_anomalies.push(format!(
                "VirtualSize ({virtual_size}) > 4× RawSize ({raw_size})"
            ));
        }

        sections.push(PeSectionReport {
            name,
            virtual_address,
            virtual_size,
            raw_offset,
            raw_size,
            characteristics: sec_chars,
            permissions,
            entropy: sec_entropy,
            anomalies: sec_anomalies,
        });
    }

    // Overlay detection (trailing data beyond last mapped raw section)
    let (overlay_offset, overlay_size) = if max_raw_end > 0 && full_file_size > max_raw_end {
        (Some(max_raw_end), full_file_size - max_raw_end)
    } else {
        (None, 0)
    };

    if overlay_size > 0 {
        global_anomalies.push(format!(
            "Overlay detected at offset 0x{max_raw_end:X} ({overlay_size} trailing bytes)."
        ));
    }

    if header_checksum != 0 && !checksum_valid {
        global_anomalies.push(format!(
            "PE header checksum mismatch (header: 0x{header_checksum:08X}, computed: 0x{computed_checksum:08X})."
        ));
    }

    if sections.iter().any(|s| s.permissions.contains("WX")) {
        global_anomalies
            .push("Contains RWX (simultaneously writable and executable) section.".into());
    }

    let mitigations = parse_mitigations(dll_chars, is_pe64);
    if !mitigations.aslr {
        global_anomalies.push("ASLR (DYNAMIC_BASE) is disabled.".into());
    }
    if !mitigations.dep_nx {
        global_anomalies.push("DEP / NX_COMPAT is disabled.".into());
    }

    // Parse Imports & compute deterministic SHA-256 ImpHash
    let (imports, total_imported_functions, imphash_sha256) = match import_dir {
        Some((rva, _size)) if rva != 0 => parse_imports(bytes, &sections, rva, is_pe64),
        _ => (Vec::new(), 0, None),
    };

    // Parse Exports
    let (exports, total_exported_functions) = match export_dir {
        Some((rva, _size)) if rva != 0 => parse_exports(bytes, &sections, rva),
        _ => (Vec::new(), 0),
    };

    let timestamp_utc = if time_date_stamp > 0 {
        DateTime::<Utc>::from_timestamp(time_date_stamp as i64, 0).map(|dt| dt.to_rfc3339())
    } else {
        None
    };

    Some(PeStructureSummary {
        is_pe: true,
        format_label,
        machine: machine_label(machine_raw).to_string(),
        subsystem: subsystem_label(subsystem_raw).to_string(),
        is_dll: (characteristics & 0x2000) != 0,
        timestamp_utc,
        entry_point_rva,
        image_base,
        section_count: sections.len(),
        header_checksum,
        computed_checksum,
        checksum_valid,
        overlay_offset,
        overlay_size,
        authenticode_status,
        imphash_sha256,
        mitigations,
        sections,
        imports,
        total_imported_functions,
        exports,
        total_exported_functions,
        anomalies: global_anomalies,
    })
}

fn parse_mitigations(dll_chars: u16, is_pe64: bool) -> PeMitigations {
    let high_entropy_va = (dll_chars & 0x0020) != 0;
    let aslr = (dll_chars & 0x0040) != 0;
    let force_integrity = (dll_chars & 0x0080) != 0;
    let dep_nx = (dll_chars & 0x0100) != 0;
    let no_seh = (dll_chars & 0x0400) != 0;
    let app_container = (dll_chars & 0x1000) != 0;
    let cfg = (dll_chars & 0x4000) != 0;
    let terminal_server_aware = (dll_chars & 0x8000) != 0;

    let mut score: u8 = 0;
    if aslr {
        score += 25;
    }
    if dep_nx {
        score += 25;
    }
    if cfg {
        score += 20;
    }
    if is_pe64 {
        if high_entropy_va {
            score += 15;
        }
        if force_integrity {
            score += 10;
        }
        if terminal_server_aware {
            score += 5;
        }
    } else {
        if no_seh {
            score += 15;
        }
        if force_integrity {
            score += 10;
        }
        if terminal_server_aware {
            score += 5;
        }
    }

    PeMitigations {
        aslr,
        high_entropy_va,
        dep_nx,
        cfg,
        no_seh,
        force_integrity,
        app_container,
        terminal_server_aware,
        mitigation_score: score.min(100),
    }
}

/// Computes the official Windows PE CheckSumMappedFile 16-bit end-around-carry checksum
/// skipping the 4-byte checksum field itself and adding file length.
pub fn compute_pe_checksum(bytes: &[u8], checksum_field_offset: usize) -> u32 {
    let mut sum: u64 = 0;
    let mut i = 0usize;
    while i < bytes.len() {
        if i == checksum_field_offset || i == checksum_field_offset + 2 {
            i += 2;
            continue;
        }
        let lo = bytes[i] as u64;
        let hi = if i + 1 < bytes.len() {
            bytes[i + 1] as u64
        } else {
            0
        };
        sum += lo | (hi << 8);
        sum = (sum & 0xFFFF) + (sum >> 16);
        i += 2;
    }
    sum = (sum & 0xFFFF) + (sum >> 16);
    (sum as u32).wrapping_add(bytes.len() as u32)
}

fn rva_to_offset(rva: u32, sections: &[PeSectionReport]) -> Option<usize> {
    for sec in sections {
        let span = sec.virtual_size.max(sec.raw_size);
        if rva >= sec.virtual_address && rva < sec.virtual_address.saturating_add(span) {
            let delta = rva - sec.virtual_address;
            if delta < sec.raw_size {
                return (sec.raw_offset as usize).checked_add(delta as usize);
            }
        }
    }
    None
}

fn read_cstr(bytes: &[u8], offset: usize, max_len: usize) -> Option<String> {
    if offset >= bytes.len() {
        return None;
    }
    let slice = &bytes[offset..bytes.len().min(offset + max_len)];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    if end == 0 {
        return None;
    }
    Some(String::from_utf8_lossy(&slice[..end]).to_string())
}

fn parse_imports(
    bytes: &[u8],
    sections: &[PeSectionReport],
    import_rva: u32,
    is_pe64: bool,
) -> (Vec<PeImportDll>, usize, Option<String>) {
    let Some(mut desc_off) = rva_to_offset(import_rva, sections) else {
        return (Vec::new(), 0, None);
    };

    let mut dlls = Vec::new();
    let mut total_funcs = 0usize;
    let mut imphash_tokens = Vec::new();

    for _ in 0..MAX_IMPORT_DLLS {
        if desc_off + 20 > bytes.len() {
            break;
        }
        let orig_first_thunk = read_u32(bytes, desc_off).unwrap_or(0);
        let name_rva = read_u32(bytes, desc_off + 12).unwrap_or(0);
        let first_thunk = read_u32(bytes, desc_off + 16).unwrap_or(0);
        if orig_first_thunk == 0 && name_rva == 0 && first_thunk == 0 {
            break;
        }

        let dll_name = rva_to_offset(name_rva, sections)
            .and_then(|off| read_cstr(bytes, off, 128))
            .unwrap_or_else(|| "<unknown.dll>".to_string());

        let normalized_dll = dll_name
            .to_ascii_lowercase()
            .trim_end_matches(".dll")
            .trim_end_matches(".ocx")
            .trim_end_matches(".sys")
            .to_string();

        let thunk_rva = if orig_first_thunk != 0 {
            orig_first_thunk
        } else {
            first_thunk
        };

        let mut functions = Vec::new();
        let mut dll_func_count = 0usize;
        if let Some(mut thunk_off) = rva_to_offset(thunk_rva, sections) {
            let step = if is_pe64 { 8 } else { 4 };
            for _ in 0..2048 {
                if thunk_off + step > bytes.len() {
                    break;
                }
                let val = if is_pe64 {
                    read_u64(bytes, thunk_off).unwrap_or(0)
                } else {
                    read_u32(bytes, thunk_off).unwrap_or(0) as u64
                };
                if val == 0 {
                    break;
                }
                let is_ordinal = if is_pe64 {
                    (val & 0x8000_0000_0000_0000) != 0
                } else {
                    (val & 0x8000_0000) != 0
                };
                let fn_name = if is_ordinal {
                    format!("ord{}", val & 0xFFFF)
                } else {
                    rva_to_offset((val & 0x7FFF_FFFF) as u32, sections)
                        .and_then(|off| read_cstr(bytes, off + 2, 160))
                        .unwrap_or_else(|| format!("rva_0x{val:X}"))
                };

                imphash_tokens.push(format!("{normalized_dll}.{}", fn_name.to_ascii_lowercase()));
                dll_func_count += 1;
                total_funcs += 1;
                if functions.len() < MAX_IMPORTS_PER_DLL {
                    functions.push(fn_name);
                }
                thunk_off += step;
            }
        }

        dlls.push(PeImportDll {
            dll_name,
            function_count: dll_func_count,
            functions,
        });
        desc_off += 20;
    }

    let imphash = if imphash_tokens.is_empty() {
        None
    } else {
        let mut hasher = Sha256::new();
        hasher.update(imphash_tokens.join(",").as_bytes());
        let digest = hasher.finalize();
        Some(digest.iter().map(|b| format!("{b:02x}")).collect())
    };

    (dlls, total_funcs, imphash)
}

fn parse_exports(
    bytes: &[u8],
    sections: &[PeSectionReport],
    export_rva: u32,
) -> (Vec<String>, usize) {
    let Some(off) = rva_to_offset(export_rva, sections) else {
        return (Vec::new(), 0);
    };
    if off + 40 > bytes.len() {
        return (Vec::new(), 0);
    }

    let num_names = read_u32(bytes, off + 24).unwrap_or(0) as usize;
    let names_rva = read_u32(bytes, off + 32).unwrap_or(0);
    let Some(names_off) = rva_to_offset(names_rva, sections) else {
        return (Vec::new(), num_names);
    };

    let mut exports = Vec::new();
    let cap = num_names.min(MAX_EXPORTS);
    for i in 0..cap {
        let ptr_off = names_off.saturating_add(i * 4);
        if ptr_off + 4 > bytes.len() {
            break;
        }
        if let Some(name_rva) = read_u32(bytes, ptr_off) {
            if let Some(name_off) = rva_to_offset(name_rva, sections) {
                if let Some(name) = read_cstr(bytes, name_off, 160) {
                    exports.push(name);
                }
            }
        }
    }

    (exports, num_names)
}

fn read_data_dir(bytes: &[u8], base: usize, idx: usize) -> Option<(u32, u32)> {
    let off = base.checked_add(idx * 8)?;
    let rva = read_u32(bytes, off)?;
    let size = read_u32(bytes, off + 4)?;
    Some((rva, size))
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    let slice = bytes.get(offset..offset + 8)?;
    Some(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn machine_label(code: u16) -> &'static str {
    match code {
        0x8664 => "x86_64 (AMD64)",
        0x014C => "x86 (i386)",
        0xAA64 => "ARM64 (AArch64)",
        0x01C0 => "ARM",
        0x0200 => "IA-64",
        _ => "Unknown Machine",
    }
}

fn subsystem_label(code: u16) -> &'static str {
    match code {
        1 => "Native",
        2 => "Windows GUI",
        3 => "Windows CUI (Console)",
        5 => "OS/2 CUI",
        7 => "POSIX CUI",
        9 => "Windows CE GUI",
        10 => "EFI Application",
        14 => "Xbox",
        _ => "Unknown Subsystem",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gracefully_rejects_malformed_and_truncated_pe_headers_without_panicking() {
        assert!(parse_pe_structure(b"", 0, None).is_none());
        assert!(parse_pe_structure(b"MZ", 2, None).is_none());

        // Maliciously huge e_lfanew pointing out of bounds
        let mut bad_lfanew = vec![0u8; 0x80];
        bad_lfanew[0] = b'M';
        bad_lfanew[1] = b'Z';
        bad_lfanew[0x3C..0x40].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        assert!(parse_pe_structure(&bad_lfanew, bad_lfanew.len() as u64, None).is_none());
    }

    #[test]
    fn parses_minimal_valid_pe64_and_detects_rwx_and_mitigations() {
        let mut pe = vec![0u8; 0x400];
        pe[0] = b'M';
        pe[1] = b'Z';
        pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        // PE\0\0
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        // COFF: AMD64, 1 section, opt header 0xF0, DLL flag
        pe[0x84..0x86].copy_from_slice(&0x8664u16.to_le_bytes());
        pe[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
        pe[0x94..0x96].copy_from_slice(&0x00F0u16.to_le_bytes());
        pe[0x96..0x98].copy_from_slice(&0x2022u16.to_le_bytes());
        // Optional header at 0x98: PE32+ magic 0x020B
        pe[0x98..0x9A].copy_from_slice(&0x020Bu16.to_le_bytes());
        // Subsystem Windows GUI (2) at 0x98 + 68 = 0xDC
        pe[0xDC..0xDE].copy_from_slice(&2u16.to_le_bytes());
        // DllCharacteristics: ASLR | DEP | CFG | HighEntropyVA (0x4160)
        pe[0xDE..0xE0].copy_from_slice(&0x4160u16.to_le_bytes());
        // Section table at 0x98 + 0xF0 = 0x188
        pe[0x188..0x18D].copy_from_slice(b".text");
        pe[0x188 + 8..0x188 + 12].copy_from_slice(&0x100u32.to_le_bytes()); // virtual_size
        pe[0x188 + 12..0x188 + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // virtual_addr
        pe[0x188 + 16..0x188 + 20].copy_from_slice(&0x100u32.to_le_bytes()); // raw_size
        pe[0x188 + 20..0x188 + 24].copy_from_slice(&0x200u32.to_le_bytes()); // raw_offset
                                                                             // RWX characteristics (0xE0000020)
        pe[0x188 + 36..0x188 + 40].copy_from_slice(&0xE000_0020u32.to_le_bytes());

        // Write valid PE checksum at 0x98 + 64 = 0xD8
        let csum = compute_pe_checksum(&pe, 0xD8);
        pe[0xD8..0xDC].copy_from_slice(&csum.to_le_bytes());

        let parsed = parse_pe_structure(&pe, pe.len() as u64, Some("NotSigned".into())).unwrap();
        assert!(parsed.is_pe);
        assert!(parsed.is_dll);
        assert_eq!(parsed.machine, "x86_64 (AMD64)");
        assert!(parsed.checksum_valid);
        assert!(parsed.mitigations.aslr);
        assert!(parsed.mitigations.dep_nx);
        assert!(parsed.mitigations.cfg);
        assert_eq!(parsed.sections.len(), 1);
        assert_eq!(parsed.sections[0].permissions, "RWX");
        assert!(parsed.sections[0]
            .anomalies
            .iter()
            .any(|a| a.contains("RWX")));
    }
}
