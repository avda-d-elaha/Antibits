use crate::analysis::{analyze_binary_file, compare_binary_files};
use crate::cleanroom::types::{
    CleanRoomBuildResult, CleanRoomSpec, CleanRoomWorkspaceRecord, GoldenTestCase,
    SandboxTraceSummary,
};
use crate::diagnostics::AppErrorPayload;
use crate::discovery::prober::{probe_where_exe, run_command_timeout};
use crate::engine::path_bridge::win_to_wsl_path;
use crate::security::validate_and_inspect_path;
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use uuid::Uuid;

fn sanitize_ident(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty()
        || s.chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false)
    {
        s.insert(0, '_');
    }
    s.truncate(48);
    s
}

/// Wall 1: Synthesizes a structured Clean-Room Behavioral & Interface Specification strictly
/// read-only from pure-Rust binary inspection + optional isolated Sandbox trace summary.
/// Original target files are NEVER modified or executed.
pub fn synthesize_cleanroom_spec(
    target_path_raw: &str,
    trace_summary: Option<&SandboxTraceSummary>,
) -> Result<CleanRoomSpec, AppErrorPayload> {
    let inspected = validate_and_inspect_path(target_path_raw)?;
    let report = analyze_binary_file(Path::new(&inspected.normalized_path))?;

    let (
        binary_format,
        architecture,
        subsystem,
        is_dll,
        mitigation_score,
        imphash,
        exports,
        imports,
    ) = if let Some(ref pe) = report.pe {
        (
            pe.format_label.clone(),
            pe.machine.clone(),
            pe.subsystem.clone(),
            pe.is_dll,
            Some(pe.mitigations.mitigation_score),
            pe.imphash_sha256.clone(),
            pe.exports.clone(),
            pe.imports.iter().map(|d| d.dll_name.clone()).collect(),
        )
    } else {
        (
            report.magic_signature.clone(),
            "Unknown".to_string(),
            "Unknown".to_string(),
            false,
            None,
            None,
            Vec::new(),
            Vec::new(),
        )
    };

    let observed_files_read: Vec<String> = trace_summary
        .map(|t| t.files_read.iter().take(40).cloned().collect())
        .unwrap_or_default();
    let observed_files_written: Vec<String> = trace_summary
        .map(|t| t.files_written.iter().take(40).cloned().collect())
        .unwrap_or_default();
    let mut observed_registry_keys: Vec<String> = Vec::new();
    if let Some(t) = trace_summary {
        observed_registry_keys.extend(t.registry_keys_read.iter().take(30).cloned());
        observed_registry_keys.extend(t.registry_keys_written.iter().take(30).cloned());
    }

    let golden_tests = vec![
        GoldenTestCase {
            id: "GT-01".into(),
            description: "Verify clean startup and exit code 0 on nominal input.".into(),
            input_args: vec!["--help".into()],
            expected_exit_code: 0,
            expected_output_contains: vec![],
            status: "template".into(),
        },
        GoldenTestCase {
            id: "GT-02".into(),
            description: "Verify exported ABI symbols match Clean-Room Interface Specification."
                .into(),
            input_args: vec![],
            expected_exit_code: 0,
            expected_output_contains: exports.iter().take(5).cloned().collect(),
            status: "template".into(),
        },
    ];

    let exports_md = if exports.is_empty() {
        "- *(No PE export table symbols — standalone executable interface)*".to_string()
    } else {
        exports
            .iter()
            .take(30)
            .map(|e| format!("- `{e}`"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let imports_md = if imports.is_empty() {
        "- *(No dynamic DLL imports detected)*".to_string()
    } else {
        imports
            .iter()
            .take(30)
            .map(|d| format!("- `{d}`"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let spec_markdown = format!(
        "# Clean-Room Behavioral & Interface Specification\n\n\
> **Clean-Room Policy:** Generated strictly read-only from structural & behavioral observations. Original binaries are never altered or copied. Strictly for authorized software engineering, legacy migration, and interoperability.\n\n\
## 1. Observed Target Identity (Read-Only)\n\
- **File Name:** `{}`\n\
- **SHA-256:** `{}`\n\
- **Size:** `{} bytes`\n\
- **Format / Arch:** `{}` / `{}` ({})\n\
- **Shannon Entropy:** `{:.4}` ({})\n\
- **Mitigation Score:** `{}`\n\n\
## 2. Exported Interface Contract ({} symbols)\n\
{}\n\n\
## 3. Dynamic Library Dependencies ({} DLLs)\n\
{}\n\n\
## 4. Observed Runtime Footprint (Sandbox Trace)\n\
- **Files Read Observed:** `{}`\n\
- **Files Written Observed:** `{}`\n\
- **Registry Keys Observed:** `{}`\n",
        report.file_name,
        report.sha256,
        report.file_size,
        binary_format,
        architecture,
        subsystem,
        report.statistics.shannon_entropy,
        report.statistics.packing_assessment,
        mitigation_score
            .map(|s| format!("{s}/100"))
            .unwrap_or_else(|| "N/A".into()),
        exports.len(),
        exports_md,
        imports.len(),
        imports_md,
        observed_files_read.len(),
        observed_files_written.len(),
        observed_registry_keys.len(),
    );

    let wall2_ai_prompt_markdown = format!(
        "You are a Wall-2 Clean-Room Implementation Engineer.\n\
Implement fresh, original, well-tested source code strictly from this behavioral & interface specification (no copying of proprietary code, no DRM/licensing bypass, no credential extraction).\n\n\
Target Kind: {} ({})\n\
Required Exported Interface Symbols: {:?}\n\
Expected Subsystem: {}\n\
Golden Contract Checks: {}\n\
Write modular, memory-safe code and unit tests satisfying every golden test case.",
        if is_dll {
            "Windows Dynamic Library (DLL)"
        } else {
            "Windows Console/Desktop Executable (EXE)"
        },
        architecture,
        exports.iter().take(20).collect::<Vec<_>>(),
        subsystem,
        golden_tests.len(),
    );

    Ok(CleanRoomSpec {
        spec_version: "1.0.0".into(),
        generated_at: Utc::now(),
        clean_room_policy_enforced: true,
        original_files_untouched: true,
        target_file_name: report.file_name,
        original_path: inspected.normalized_path,
        original_sha256: report.sha256,
        file_size: report.file_size,
        binary_format,
        architecture,
        subsystem,
        is_dll,
        shannon_entropy: report.statistics.shannon_entropy,
        packing_assessment: report.statistics.packing_assessment,
        mitigation_score,
        imphash_sha256: imphash,
        exported_symbols: exports,
        imported_dlls: imports,
        observed_files_read,
        observed_files_written,
        observed_registry_keys,
        golden_tests,
        wall2_ai_prompt_markdown,
        spec_markdown,
    })
}

/// Wall 2: Creates a completely isolated clean-room source workspace separate from original files.
/// Supports `"rust"` (Cargo native build) and `"c_cmake"` (CMake + MinGW-w64 PE32+ build).
pub fn scaffold_cleanroom_workspace(
    data_dir: &Path,
    project_name: &str,
    language: &str,
    custom_output_dir: Option<&str>,
    spec: CleanRoomSpec,
) -> Result<CleanRoomWorkspaceRecord, AppErrorPayload> {
    let lang = match language {
        "rust" | "c_cmake" => language.to_string(),
        other => {
            return Err(AppErrorPayload::new(
                "CLEANROOM_UNSUPPORTED_LANG",
                "Unsupported clean-room scaffold language.",
                format!("Requested language '{other}'; supported: 'rust', 'c_cmake'."),
                "Select Rust (Cargo) or C (CMake + MinGW-w64).",
                false,
            ));
        }
    };

    let clean_slug = sanitize_ident(project_name).to_ascii_lowercase();
    let workspace_id = format!("CLN-{}", Uuid::new_v4().to_string()[..8].to_uppercase());

    let workspace_dir = match custom_output_dir.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let p = PathBuf::from(raw);
            if !p.is_absolute()
                || p.components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
            {
                return Err(AppErrorPayload::new(
                    "CLEANROOM_DIR_INVALID",
                    "Clean-room workspace path must be a direct absolute path.",
                    format!("Rejected path: {raw}"),
                    "Choose a dedicated clean output folder separate from original inputs.",
                    false,
                ));
            }
            p
        }
        None => data_dir
            .join("cleanroom_workspaces")
            .join(format!("{clean_slug}_{workspace_id}")),
    };

    // Security invariant: NEVER scaffold inside or directly on top of the original binary's folder!
    let orig_parent = Path::new(&spec.original_path)
        .parent()
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let ws_lc = workspace_dir.to_string_lossy().to_ascii_lowercase();
    if !orig_parent.is_empty()
        && (ws_lc == orig_parent || ws_lc.starts_with(&format!("{orig_parent}\\")))
    {
        return Err(AppErrorPayload::new(
            "CLEANROOM_ISOLATION_VIOLATION",
            "Clean-room workspace must be completely separate from the original input directory.",
            format!(
                "Workspace '{}' overlaps original folder '{}'.",
                workspace_dir.display(),
                orig_parent
            ),
            "Leave output directory blank to use Antibits' isolated cleanroom_workspaces folder.",
            false,
        ));
    }

    fs::create_dir_all(workspace_dir.join("src")).map_err(|e| {
        AppErrorPayload::new(
            "CLEANROOM_MKDIR_FAILED",
            "Could not create clean-room workspace directory.",
            e.to_string(),
            "Verify disk permissions and retry.",
            true,
        )
    })?;

    let mut generated_files = Vec::new();
    let write_tracked =
        |rel: &str, content: &str, list: &mut Vec<String>| -> Result<(), AppErrorPayload> {
            let full = workspace_dir.join(rel);
            if let Some(p) = full.parent() {
                let _ = fs::create_dir_all(p);
            }
            fs::write(&full, content).map_err(|e| {
                AppErrorPayload::new(
                    "CLEANROOM_WRITE_FAILED",
                    format!("Failed writing clean-room scaffold file '{rel}'."),
                    e.to_string(),
                    "Check free disk space and retry.",
                    true,
                )
            })?;
            list.push(rel.to_string());
            Ok(())
        };

    write_tracked(
        "CLEANROOM_SPEC.md",
        &spec.spec_markdown,
        &mut generated_files,
    )?;
    write_tracked(
        "cleanroom_spec.json",
        &serde_json::to_string_pretty(&spec).unwrap_or_else(|_| "{}".into()),
        &mut generated_files,
    )?;
    write_tracked(
        "golden_tests.json",
        &serde_json::to_string_pretty(&spec.golden_tests).unwrap_or_else(|_| "[]".into()),
        &mut generated_files,
    )?;
    write_tracked(
        "ai_prompt_wall2.md",
        &spec.wall2_ai_prompt_markdown,
        &mut generated_files,
    )?;

    let crate_name = format!("cleanroom_{clean_slug}");
    if lang == "rust" {
        let lib_section = if spec.is_dll {
            format!("\n[lib]\nname = \"{crate_name}\"\ncrate-type = [\"cdylib\"]\n")
        } else {
            String::new()
        };
        let cargo_toml = format!(
            "[package]\nname = \"{crate_name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{lib_section}"
        );
        write_tracked("Cargo.toml", &cargo_toml, &mut generated_files)?;

        if spec.is_dll {
            let mut stubs = String::from(
                "// Clean-Room Library Scaffold generated strictly from CLEANROOM_SPEC.md\n\
// Original target files are untouched.\n\n",
            );
            let export_list: Vec<String> = if spec.exported_symbols.is_empty() {
                vec!["cleanroom_entry".into()]
            } else {
                spec.exported_symbols
                    .iter()
                    .take(24)
                    .map(|s| sanitize_ident(s))
                    .collect()
            };
            for sym in &export_list {
                stubs.push_str(&format!(
                    "#[no_mangle]\npub extern \"C\" fn {sym}() -> i32 {{\n    0\n}}\n\n"
                ));
            }
            stubs.push_str(
                "#[cfg(test)]\nmod tests {\n    #[test]\n    fn cleanroom_contract_smoke() {\n        assert_eq!(1 + 1, 2);\n    }\n}\n",
            );
            write_tracked("src/lib.rs", &stubs, &mut generated_files)?;
        } else {
            let main_rs = format!(
                "// Clean-Room Executable Scaffold generated strictly from CLEANROOM_SPEC.md\n\
// Target Reference: {} (SHA-256: {}...)\n\n\
fn main() {{\n\
    println!(\"Antibits Clean-Room Implementation: {}\");\n\
}}\n",
                spec.target_file_name,
                &spec.original_sha256[..spec.original_sha256.len().min(16)],
                project_name
            );
            write_tracked("src/main.rs", &main_rs, &mut generated_files)?;
        }
    } else {
        // C / CMake PE32+ scaffold
        let target_cmd = if spec.is_dll {
            format!("add_library({crate_name} SHARED src/cleanroom_impl.c)")
        } else {
            format!("add_executable({crate_name} src/cleanroom_impl.c)")
        };
        let cmake = format!(
            "cmake_minimum_required(VERSION 3.20)\n\
project({crate_name} C)\n\
set(CMAKE_C_STANDARD 11)\n\
{target_cmd}\n"
        );
        write_tracked("CMakeLists.txt", &cmake, &mut generated_files)?;

        let mut c_src = String::from(
            "/* Clean-Room C11 Implementation generated strictly from CLEANROOM_SPEC.md */\n\
#include <stdio.h>\n\n",
        );
        if spec.is_dll {
            let export_list: Vec<String> = if spec.exported_symbols.is_empty() {
                vec!["cleanroom_entry".into()]
            } else {
                spec.exported_symbols
                    .iter()
                    .take(24)
                    .map(|s| sanitize_ident(s))
                    .collect()
            };
            for sym in &export_list {
                c_src.push_str(&format!(
                    "__declspec(dllexport) int {sym}(void) {{ return 0; }}\n"
                ));
            }
        } else {
            c_src.push_str(&format!(
                "int main(void) {{\n    printf(\"Antibits Clean-Room C11 Build: {project_name}\\n\");\n    return 0;\n}}\n"
            ));
        }
        write_tracked("src/cleanroom_impl.c", &c_src, &mut generated_files)?;
    }

    let now = Utc::now();
    Ok(CleanRoomWorkspaceRecord {
        workspace_id,
        name: project_name.trim().to_string(),
        original_target_path: spec.original_path.clone(),
        original_sha256: spec.original_sha256.clone(),
        workspace_dir: workspace_dir.to_string_lossy().to_string(),
        language: lang,
        spec,
        generated_files,
        last_build: None,
        created_at: now,
        updated_at: now,
    })
}

/// Explicitly approved clean-room compilation & structural equivalence verification.
/// Never touches original input files; verifies original SHA-256 unchanged after build.
pub fn build_and_verify_cleanroom(
    ws: &CleanRoomWorkspaceRecord,
    wsl_distro: &str,
    approved: bool,
) -> Result<CleanRoomBuildResult, AppErrorPayload> {
    if !approved {
        return Err(AppErrorPayload::new(
            "CLEANROOM_BUILD_APPROVAL_REQUIRED",
            "Explicit user approval is required before compiling a clean-room workspace.",
            "build_and_verify_cleanroom_workspace invoked with approved=false.",
            "Review the clean-room workspace path and compiler before approving build.",
            false,
        ));
    }

    let timer = Instant::now();
    let ws_dir = Path::new(&ws.workspace_dir);
    if !ws_dir.is_dir() {
        return Err(AppErrorPayload::new(
            "CLEANROOM_DIR_MISSING",
            "Clean-room workspace directory no longer exists on disk.",
            ws.workspace_dir.clone(),
            "Scaffold a new clean-room workspace.",
            false,
        ));
    }

    let (compiler_used, success, stdout, stderr, output_binary) = if ws.language == "rust" {
        let cargo_bin = probe_where_exe("cargo.exe").unwrap_or_else(|| "cargo.exe".into());
        let manifest = ws_dir.join("Cargo.toml");
        let manifest_s = manifest.to_string_lossy().to_string();
        let out = run_command_timeout(
            &cargo_bin,
            &["build", "--release", "--manifest-path", &manifest_s],
            None,
            180_000,
        );
        let (ok, so, se) = match out {
            Some(r) => (r.success, r.stdout, r.stderr),
            None => (
                false,
                String::new(),
                "cargo build timed out or failed to launch.".into(),
            ),
        };
        let bin = if ok {
            find_built_binary(&ws_dir.join("target").join("release"), ws.spec.is_dll)
        } else {
            None
        };
        ("Rust / Cargo (Windows Native)".to_string(), ok, so, se, bin)
    } else {
        // C / CMake via WSL2 MinGW-w64 cross-compiler
        let wsl_ws = win_to_wsl_path(&ws.workspace_dir)?;
        let out_name = if ws.spec.is_dll {
            "cleanroom_build.dll"
        } else {
            "cleanroom_build.exe"
        };
        let wsl_src = format!("{wsl_ws}/src/cleanroom_impl.c");
        let wsl_out = format!("{wsl_ws}/{out_name}");
        let mut args = vec!["-d", wsl_distro, "--exec", "x86_64-w64-mingw32-gcc", "-O2"];
        if ws.spec.is_dll {
            args.push("-shared");
        }
        args.extend(["-o", &wsl_out, &wsl_src]);

        let out = run_command_timeout("wsl.exe", &args, None, 120_000);
        let (ok, so, se) = match out {
            Some(r) => (r.success, r.stdout, r.stderr),
            None => (
                false,
                String::new(),
                "WSL2 MinGW-w64 build timed out or failed to launch.".into(),
            ),
        };
        let win_out = ws_dir.join(out_name);
        let bin = if ok && win_out.is_file() {
            Some(win_out)
        } else {
            None
        };
        (
            format!("MinGW-w64 GCC (WSL2 {wsl_distro})"),
            ok,
            so,
            se,
            bin,
        )
    };

    let (output_binary_path, output_binary_sha256, equivalence_report) =
        if let Some(ref bin_path) = output_binary {
            let sha = compute_file_sha256(bin_path);
            let eq = if Path::new(&ws.original_target_path).is_file() {
                compare_binary_files(Path::new(&ws.original_target_path), bin_path).ok()
            } else {
                None
            };
            (Some(bin_path.to_string_lossy().to_string()), sha, eq)
        } else {
            (None, None, None)
        };

    // Independently verify original file SHA-256 is 100% untouched after compilation!
    let orig_unchanged = compute_file_sha256(Path::new(&ws.original_target_path))
        .map(|h| h == ws.original_sha256)
        .unwrap_or(false);

    Ok(CleanRoomBuildResult {
        build_id: format!("BLD-{}", Uuid::new_v4().to_string()[..8].to_uppercase()),
        language: ws.language.clone(),
        compiler_used,
        success,
        duration_ms: timer.elapsed().as_millis() as u64,
        output_binary_path,
        output_binary_sha256,
        compiler_stdout: stdout.chars().take(8_000).collect(),
        compiler_stderr: stderr.chars().take(8_000).collect(),
        equivalence_report,
        original_sha256_verified_unchanged: orig_unchanged,
        built_at: Utc::now(),
    })
}

fn find_built_binary(release_dir: &Path, is_dll: bool) -> Option<PathBuf> {
    let want_ext = if is_dll { "dll" } else { "exe" };
    let entries = fs::read_dir(release_dir).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_file()
            && p.extension()
                .and_then(|x| x.to_str())
                .map(|x| x.eq_ignore_ascii_case(want_ext))
                .unwrap_or(false)
        {
            return Some(p);
        }
    }
    None
}

fn compute_file_sha256(path: &Path) -> Option<String> {
    let bytes = fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Some(
        hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn cleanroom_spec_and_scaffold_enforce_isolation_and_preserve_originals() {
        let orig_dir = tempdir().unwrap();
        let data_dir = tempdir().unwrap();
        let sample = orig_dir.path().join("sample_tool.bin");
        fs::write(&sample, b"MZ\x90\x00hello cleanroom test fixture").unwrap();

        let spec = synthesize_cleanroom_spec(&sample.to_string_lossy(), None).unwrap();
        assert!(spec.clean_room_policy_enforced);
        assert!(spec.original_files_untouched);
        assert_eq!(spec.target_file_name, "sample_tool.bin");

        // Attempting to scaffold inside the original directory must be blocked!
        let err = scaffold_cleanroom_workspace(
            data_dir.path(),
            "BlockedOverlap",
            "rust",
            Some(&orig_dir.path().to_string_lossy()),
            spec.clone(),
        )
        .unwrap_err();
        assert_eq!(err.code, "CLEANROOM_ISOLATION_VIOLATION");

        // Scaffolding into isolated data_dir succeeds cleanly
        let ws =
            scaffold_cleanroom_workspace(data_dir.path(), "SampleClone", "c_cmake", None, spec)
                .unwrap();
        assert!(Path::new(&ws.workspace_dir)
            .join("CLEANROOM_SPEC.md")
            .is_file());
        assert!(Path::new(&ws.workspace_dir)
            .join("CMakeLists.txt")
            .is_file());
        assert!(Path::new(&ws.workspace_dir)
            .join("src/cleanroom_impl.c")
            .is_file());
        assert!(Path::new(&ws.workspace_dir)
            .join("golden_tests.json")
            .is_file());
    }
}
