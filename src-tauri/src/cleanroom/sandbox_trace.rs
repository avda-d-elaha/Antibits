use crate::cleanroom::types::{DifferentialTraceReport, SandboxTraceSession, SandboxTraceSummary};
use crate::diagnostics::AppErrorPayload;
use crate::security::validate_and_inspect_path;
use chrono::Utc;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

const MAX_TRACE_PARSE_BYTES: usize = 8 * 1024 * 1024; // 8 MB bounded parse cap
const MAX_UNIQUE_PATHS: usize = 250;

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Prepares a strictly isolated Windows Sandbox `.wsb` behavioral tracing session.
/// Network is ALWAYS disabled; original input directory is ALWAYS mapped `<ReadOnly>true</ReadOnly>`.
/// Never executes the target binary on the host OS.
pub fn prepare_isolated_sandbox_session(
    data_dir: &Path,
    target_path_raw: &str,
    extra_discovery_paths: &[String],
) -> Result<SandboxTraceSession, AppErrorPayload> {
    let inspected = validate_and_inspect_path(target_path_raw)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "TRACE_TARGET_IS_DIR",
            "Sandbox trace target must be a binary file (.exe or .dll), not a directory.",
            format!("Rejected directory target: {}", inspected.normalized_path),
            "Select an executable or library file for isolated Sandbox tracing.",
            false,
        ));
    }

    let target_path = PathBuf::from(&inspected.normalized_path);
    let target_parent = target_path.parent().ok_or_else(|| {
        AppErrorPayload::new(
            "TRACE_PARENT_MISSING",
            "Could not resolve parent directory of target file.",
            inspected.normalized_path.clone(),
            "Select a file inside a valid directory.",
            false,
        )
    })?;

    let session_id = format!("TRC-{}", Uuid::new_v4().to_string()[..8].to_uppercase());
    let session_root = data_dir.join("sandbox_traces").join(&session_id);
    let output_dir = session_root.join("out");
    fs::create_dir_all(&output_dir).map_err(|e| {
        AppErrorPayload::new(
            "TRACE_DIR_CREATE_FAILED",
            "Failed creating isolated Sandbox trace session directory.",
            e.to_string(),
            "Check disk space and local AppData permissions.",
            true,
        )
    })?;

    let sandbox_tools_dir = find_rea_sandbox_tools_dir(extra_discovery_paths);
    let procmon_staged = sandbox_tools_dir
        .as_ref()
        .map(|d| d.join("Sysinternals").join("Procmon64.exe").is_file())
        .unwrap_or(false);
    let frida_staged = sandbox_tools_dir
        .as_ref()
        .map(|d| d.join("Frida").join("python").join("python.exe").is_file())
        .unwrap_or(false);
    let sandbox_available = Path::new(r"C:\Windows\System32\WindowsSandbox.exe").is_file();

    // Write read-only helper instructions & Procmon trace runner inside the session output folder
    let runner_bat = output_dir.join("run_trace_inside_sandbox.cmd");
    let target_name = &inspected.file_name;
    let bat_body = format!(
        "@echo off\r\n\
echo === Antibits Isolated Behavioral Trace ({session_id}) ===\r\n\
echo Target (Read-Only): C:\\Antibits-Input\\{target_name}\r\n\
echo Output Folder:      C:\\Antibits-Out\\\r\n\
if exist C:\\Antibits-Tools\\Sysinternals\\Procmon64.exe (\r\n\
  echo Starting Sysinternals Procmon64 capture...\r\n\
  start \"\" C:\\Antibits-Tools\\Sysinternals\\Procmon64.exe /AcceptEula /Quiet /Minimized /BackingFile C:\\Antibits-Out\\trace.pml\r\n\
  timeout /t 3 /nobreak >nul\r\n\
)\r\n\
echo.\r\n\
echo Run your authorized test workflow inside this isolated VM, then export trace.pml to CSV:\r\n\
echo   C:\\Antibits-Tools\\Sysinternals\\Procmon64.exe /OpenLog C:\\Antibits-Out\\trace.pml /SaveAs C:\\Antibits-Out\\trace.csv\r\n\
echo Then close Windows Sandbox and click 'Parse Trace Output' in Antibits.\r\n\
cmd /k\r\n"
    );
    let _ = fs::write(&runner_bat, bat_body);

    let mut mapped_xml = format!(
        "    <MappedFolder>\r\n\
      <HostFolder>{}</HostFolder>\r\n\
      <SandboxFolder>C:\\Antibits-Input</SandboxFolder>\r\n\
      <ReadOnly>true</ReadOnly>\r\n\
    </MappedFolder>\r\n\
    <MappedFolder>\r\n\
      <HostFolder>{}</HostFolder>\r\n\
      <SandboxFolder>C:\\Antibits-Out</SandboxFolder>\r\n\
      <ReadOnly>false</ReadOnly>\r\n\
    </MappedFolder>\r\n",
        xml_escape(&target_parent.to_string_lossy()),
        xml_escape(&output_dir.to_string_lossy()),
    );

    if let Some(ref tools_dir) = sandbox_tools_dir {
        mapped_xml.push_str(&format!(
            "    <MappedFolder>\r\n\
      <HostFolder>{}</HostFolder>\r\n\
      <SandboxFolder>C:\\Antibits-Tools</SandboxFolder>\r\n\
      <ReadOnly>true</ReadOnly>\r\n\
    </MappedFolder>\r\n",
            xml_escape(&tools_dir.to_string_lossy())
        ));
    }

    let wsb_xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\r\n\
<Configuration>\r\n\
  <VGpu>Disable</VGpu>\r\n\
  <Networking>Disable</Networking>\r\n\
  <AudioInput>Disable</AudioInput>\r\n\
  <VideoInput>Disable</VideoInput>\r\n\
  <ProtectedClient>Enable</ProtectedClient>\r\n\
  <PrinterRedirection>Disable</PrinterRedirection>\r\n\
  <ClipboardRedirection>Disable</ClipboardRedirection>\r\n\
  <MappedFolders>\r\n\
{mapped_xml}  </MappedFolders>\r\n\
  <LogonCommand>\r\n\
    <Command>C:\\Antibits-Out\\run_trace_inside_sandbox.cmd</Command>\r\n\
  </LogonCommand>\r\n\
</Configuration>\r\n"
    );

    let wsb_path = session_root.join(format!("antibits_trace_{session_id}.wsb"));
    fs::write(&wsb_path, wsb_xml).map_err(|e| {
        AppErrorPayload::new(
            "TRACE_WSB_WRITE_FAILED",
            "Failed writing isolated Windows Sandbox .wsb configuration.",
            e.to_string(),
            "Verify write permissions under Antibits data directory.",
            true,
        )
    })?;

    let now = Utc::now();
    Ok(SandboxTraceSession {
        session_id,
        target_path: inspected.normalized_path,
        target_file_name: inspected.file_name,
        wsb_path: wsb_path.to_string_lossy().to_string(),
        output_dir: output_dir.to_string_lossy().to_string(),
        status: "prepared".to_string(),
        network_disabled: true,
        input_read_only: true,
        procmon_staged,
        frida_staged,
        sandbox_available,
        summary: None,
        created_at: now,
        updated_at: now,
    })
}

/// Launches Windows Sandbox strictly with an explicitly approved `.wsb` config generated by Antibits.
/// Never executes any target binary on the host OS.
pub fn launch_approved_sandbox_wsb(wsb_path: &str, approved: bool) -> Result<(), AppErrorPayload> {
    if !approved {
        return Err(AppErrorPayload::new(
            "SANDBOX_APPROVAL_REQUIRED",
            "Explicit user approval is required before launching Windows Sandbox.",
            "launch_sandbox_trace_session called with approved=false.",
            "Review the read-only/network-disabled .wsb isolation policy and approve launch.",
            false,
        ));
    }
    let sandbox_exe = Path::new(r"C:\Windows\System32\WindowsSandbox.exe");
    if !sandbox_exe.is_file() {
        return Err(AppErrorPayload::new(
            "WINDOWS_SANDBOX_MISSING",
            "Windows Sandbox is not enabled on this system.",
            r"C:\Windows\System32\WindowsSandbox.exe was not found.",
            "Enable the Windows Sandbox optional feature in Windows Features.",
            false,
        ));
    }
    let wsb = Path::new(wsb_path);
    if !wsb.is_file()
        || wsb
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| !e.eq_ignore_ascii_case("wsb"))
            .unwrap_or(true)
    {
        return Err(AppErrorPayload::new(
            "SANDBOX_WSB_INVALID",
            "Sandbox configuration file is missing or invalid.",
            format!("Invalid .wsb path: {wsb_path}"),
            "Prepare a new isolated trace session first.",
            false,
        ));
    }

    Command::new(sandbox_exe).arg(wsb).spawn().map_err(|e| {
        AppErrorPayload::new(
            "SANDBOX_LAUNCH_FAILED",
            "Failed launching Windows Sandbox VM.",
            e.to_string(),
            "Verify virtualization is enabled and no other Windows Sandbox instance is running.",
            true,
        )
    })?;
    Ok(())
}

/// Parses a Sysinternals Procmon CSV export (`trace.csv`) or Antibits JSON trace file into
/// deduplicated lists of files read/written, DLLs loaded, and registry keys read/written.
pub fn parse_trace_artifact(
    session_id: &str,
    trace_file_path: &str,
    process_filter: Option<&str>,
) -> Result<SandboxTraceSummary, AppErrorPayload> {
    let inspected = validate_and_inspect_path(trace_file_path)?;
    if inspected.is_directory {
        return Err(AppErrorPayload::new(
            "TRACE_FILE_IS_DIR",
            "Select a Procmon CSV or JSON trace file, not a directory.",
            inspected.normalized_path,
            "Choose trace.csv generated inside the session output folder.",
            false,
        ));
    }

    let raw_bytes = fs::read(&inspected.normalized_path).map_err(|e| {
        AppErrorPayload::new(
            "TRACE_READ_FAILED",
            "Could not read behavioral trace file.",
            e.to_string(),
            "Confirm Windows Sandbox has finished flushing the trace export.",
            true,
        )
    })?;
    let bounded = &raw_bytes[..raw_bytes.len().min(MAX_TRACE_PARSE_BYTES)];
    let text = String::from_utf8_lossy(bounded);

    if text.trim_start().starts_with('{') {
        if let Ok(mut parsed) = serde_json::from_str::<SandboxTraceSummary>(&text) {
            parsed.session_id = session_id.to_string();
            parsed.parsed_from_path = inspected.normalized_path;
            parsed.captured_at = Utc::now();
            return Ok(parsed);
        }
    }

    Ok(parse_procmon_csv_text(
        session_id,
        &inspected.normalized_path,
        &text,
        process_filter,
    ))
}

pub fn parse_procmon_csv_text(
    session_id: &str,
    source_path: &str,
    csv_text: &str,
    process_filter: Option<&str>,
) -> SandboxTraceSummary {
    let filter_lc = process_filter
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty());

    let mut total_events = 0usize;
    let mut processes = BTreeSet::new();
    let mut files_read = BTreeSet::new();
    let mut files_written = BTreeSet::new();
    let mut dlls_loaded = BTreeSet::new();
    let mut reg_read = BTreeSet::new();
    let mut reg_written = BTreeSet::new();

    let mut proc_col = 1usize;
    let mut op_col = 3usize;
    let mut path_col = 4usize;

    for (line_idx, raw_line) in csv_text.lines().enumerate() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let cols = split_csv_row(line);
        if line_idx == 0 {
            for (i, h) in cols.iter().enumerate() {
                let hl = h.to_ascii_lowercase();
                if hl.contains("process name") {
                    proc_col = i;
                } else if hl == "operation" {
                    op_col = i;
                } else if hl == "path" {
                    path_col = i;
                }
            }
            if cols
                .iter()
                .any(|h| h.eq_ignore_ascii_case("operation") || h.eq_ignore_ascii_case("path"))
            {
                continue;
            }
        }

        if cols.len() <= path_col.max(op_col).max(proc_col) {
            continue;
        }
        let proc_name = cols[proc_col].trim();
        let operation = cols[op_col].trim();
        let path_val = cols[path_col].trim();
        if path_val.is_empty() {
            continue;
        }
        if let Some(ref flt) = filter_lc {
            if !proc_name.to_ascii_lowercase().contains(flt) {
                continue;
            }
        }

        total_events += 1;
        if !proc_name.is_empty() && processes.len() < 64 {
            processes.insert(proc_name.to_string());
        }

        let op_lc = operation.to_ascii_lowercase();
        if op_lc == "load image" {
            if path_val.to_ascii_lowercase().ends_with(".dll")
                && dlls_loaded.len() < MAX_UNIQUE_PATHS
            {
                dlls_loaded.insert(path_val.to_string());
            }
        } else if op_lc.starts_with("reg") {
            if op_lc.contains("set") || op_lc.contains("create") || op_lc.contains("delete") {
                if reg_written.len() < MAX_UNIQUE_PATHS {
                    reg_written.insert(path_val.to_string());
                }
            } else if reg_read.len() < MAX_UNIQUE_PATHS {
                reg_read.insert(path_val.to_string());
            }
        } else if op_lc.contains("writefile")
            || op_lc.contains("setrename")
            || op_lc.contains("setdisposition")
        {
            if files_written.len() < MAX_UNIQUE_PATHS {
                files_written.insert(path_val.to_string());
            }
        } else if (op_lc.contains("readfile")
            || op_lc.contains("createfile")
            || op_lc.contains("queryopen"))
            && files_read.len() < MAX_UNIQUE_PATHS
        {
            files_read.insert(path_val.to_string());
        }
    }

    SandboxTraceSummary {
        session_id: session_id.to_string(),
        parsed_from_path: source_path.to_string(),
        total_events,
        processes_observed: processes.into_iter().collect(),
        files_read: files_read.into_iter().collect(),
        files_written: files_written.into_iter().collect(),
        dlls_loaded: dlls_loaded.into_iter().collect(),
        registry_keys_read: reg_read.into_iter().collect(),
        registry_keys_written: reg_written.into_iter().collect(),
        captured_at: Utc::now(),
    }
}

/// Differential Tracing comparator: isolates exact file, DLL, and registry deltas between two runs.
pub fn diff_trace_summaries(
    baseline: &SandboxTraceSummary,
    comparison: &SandboxTraceSummary,
) -> DifferentialTraceReport {
    let diff_sets = |a: &[String], b: &[String]| -> (Vec<String>, Vec<String>, usize) {
        let sa: BTreeSet<&String> = a.iter().collect();
        let sb: BTreeSet<&String> = b.iter().collect();
        let added = sb.difference(&sa).map(|s| (*s).clone()).collect();
        let removed = sa.difference(&sb).map(|s| (*s).clone()).collect();
        let shared = sa.intersection(&sb).count();
        (added, removed, shared)
    };

    let (new_files_read, removed_files_read, shared_files_count) =
        diff_sets(&baseline.files_read, &comparison.files_read);
    let (new_files_written, _, _) = diff_sets(&baseline.files_written, &comparison.files_written);
    let (new_dlls_loaded, _, _) = diff_sets(&baseline.dlls_loaded, &comparison.dlls_loaded);
    let (new_registry_read, _, shared_registry_count) =
        diff_sets(&baseline.registry_keys_read, &comparison.registry_keys_read);
    let (new_registry_written, _, _) = diff_sets(
        &baseline.registry_keys_written,
        &comparison.registry_keys_written,
    );

    let summary = format!(
        "Differential trace ({} -> {}): +{} new files read, +{} new files written, +{} new DLLs loaded, +{} new registry reads, +{} new registry writes.",
        baseline.session_id,
        comparison.session_id,
        new_files_read.len(),
        new_files_written.len(),
        new_dlls_loaded.len(),
        new_registry_read.len(),
        new_registry_written.len()
    );

    DifferentialTraceReport {
        baseline_session_id: baseline.session_id.clone(),
        comparison_session_id: comparison.session_id.clone(),
        new_files_read,
        removed_files_read,
        new_files_written,
        new_dlls_loaded,
        new_registry_read,
        new_registry_written,
        shared_files_count,
        shared_registry_count,
        summary,
    }
}

fn split_csv_row(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if in_quotes && chars.peek() == Some(&'"') {
                cur.push('"');
                let _ = chars.next();
            } else {
                in_quotes = !in_quotes;
            }
        } else if c == ',' && !in_quotes {
            out.push(cur.clone());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

fn find_rea_sandbox_tools_dir(extra_dirs: &[String]) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = extra_dirs
        .iter()
        .map(|d| PathBuf::from(d).join("Tools"))
        .collect();
    candidates.push(PathBuf::from(r"D:\REA-Sandbox\Tools"));
    candidates.push(PathBuf::from(r"C:\REA-Sandbox\Tools"));
    candidates.into_iter().find(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_procmon_csv_and_computes_differential_trace() {
        let csv_a = r#""Time of Day","Process Name","PID","Operation","Path","Result","Detail"
"12:00:01","app.exe","100","Load Image","C:\Windows\System32\kernel32.dll","SUCCESS",""
"12:00:02","app.exe","100","CreateFile","C:\App\config.ini","SUCCESS",""
"12:00:03","app.exe","100","RegQueryValue","HKCU\Software\MyApp\Theme","SUCCESS",""
"#;
        let csv_b = r#""Time of Day","Process Name","PID","Operation","Path","Result","Detail"
"12:01:01","app.exe","104","Load Image","C:\Windows\System32\kernel32.dll","SUCCESS",""
"12:01:02","app.exe","104","Load Image","C:\App\plugin_export.dll","SUCCESS",""
"12:01:03","app.exe","104","CreateFile","C:\App\config.ini","SUCCESS",""
"12:01:04","app.exe","104","WriteFile","C:\App\output.json","SUCCESS",""
"12:01:05","app.exe","104","RegSetValue","HKCU\Software\MyApp\LastExport","SUCCESS",""
"#;
        let a = parse_procmon_csv_text("TRC-A", "a.csv", csv_a, Some("app.exe"));
        let b = parse_procmon_csv_text("TRC-B", "b.csv", csv_b, Some("app.exe"));
        assert_eq!(a.dlls_loaded.len(), 1);
        assert_eq!(a.files_read, vec![r"C:\App\config.ini"]);
        assert_eq!(b.files_written, vec![r"C:\App\output.json"]);
        assert_eq!(
            b.registry_keys_written,
            vec![r"HKCU\Software\MyApp\LastExport"]
        );

        let diff = diff_trace_summaries(&a, &b);
        assert_eq!(diff.new_dlls_loaded, vec![r"C:\App\plugin_export.dll"]);
        assert_eq!(diff.new_files_written, vec![r"C:\App\output.json"]);
        assert_eq!(
            diff.new_registry_written,
            vec![r"HKCU\Software\MyApp\LastExport"]
        );
        assert_eq!(diff.shared_files_count, 1);
    }
}
