use crate::discovery::types::{GpuInfo, OllamaModelInfo, WslDistroInfo};
use serde::Deserialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_OUTPUT_BYTES: usize = 262_144;

#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Reads a child stdout/stderr pipe in chunks into a shared buffer so that if a Windows
/// background grandchild (e.g., `wslhost.exe` on WSL2 cold-start) inherits the write handle,
/// the parent never deadlocks waiting for EOF after the direct child exits.
pub fn spawn_bounded_pipe_reader<R: Read + Send + 'static>(
    mut pipe: R,
    max_bytes: usize,
) -> (Arc<Mutex<Vec<u8>>>, mpsc::Receiver<()>) {
    let buf = Arc::new(Mutex::new(Vec::new()));
    let buf_clone = Arc::clone(&buf);
    let (tx, rx) = mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if let Ok(mut guard) = buf_clone.lock() {
                        let rem = max_bytes.saturating_sub(guard.len());
                        if rem == 0 {
                            break;
                        }
                        guard.extend_from_slice(&chunk[..n.min(rem)]);
                    }
                }
            }
        }
        let _ = tx.try_send(());
    });
    (buf, rx)
}

/// Runs a fixed-argv subprocess with strict timeout and zero console flash on Windows.
/// Never passes user input through a shell interpreter and never deadlocks on inherited pipes.
pub fn run_command_timeout(
    program: &str,
    args: &[&str],
    stdin_payload: Option<&[u8]>,
    timeout_ms: u64,
) -> Option<CommandOutput> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());

    if stdin_payload.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().ok()?;

    if let Some(payload) = stdin_payload {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload);
            let _ = stdin.flush();
        }
    }

    let stdout_pipe = child.stdout.take()?;
    let stderr_pipe = child.stderr.take()?;

    let (out_buf, out_done) = spawn_bounded_pipe_reader(stdout_pipe, MAX_OUTPUT_BYTES);
    let (err_buf, err_done) = spawn_bounded_pipe_reader(stderr_pipe, MAX_OUTPUT_BYTES);

    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break None,
        }
    };

    let status = status?;
    let _ = out_done.recv_timeout(Duration::from_millis(600));
    let _ = err_done.recv_timeout(Duration::from_millis(400));

    let out_bytes = out_buf.lock().map(|g| g.clone()).unwrap_or_default();
    let err_bytes = err_buf.lock().map(|g| g.clone()).unwrap_or_default();

    Some(CommandOutput {
        success: status.success(),
        stdout: decode_possible_utf16(&out_bytes),
        stderr: decode_possible_utf16(&err_bytes),
    })
}

/// WSL CLI utilities on Windows often output UTF-16LE with null bytes.
pub fn decode_possible_utf16(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && (bytes[0] == 0xFF && bytes[1] == 0xFE) {
        let words: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    let null_count = bytes.iter().filter(|&&b| b == 0).count();
    if bytes.len() >= 4 && null_count > bytes.len() / 4 {
        let words: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    String::from_utf8_lossy(bytes).to_string()
}

/// Pure loopback HTTP/1.1 GET strictly restricted to 127.0.0.1 (no external network access).
pub fn http_get_loopback_json(port: u16, path: &str, timeout_ms: u64) -> Option<String> {
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().ok()?;
    let timeout = Duration::from_millis(timeout_ms);
    let mut stream = TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;

    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).ok()?;

    let mut raw = Vec::new();
    let mut limited = stream.take(524_288);
    let _ = limited.read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (headers, body) = text.split_once("\r\n\r\n")?;
    let status_line = headers.lines().next()?;
    if !status_line.contains("200") {
        return None;
    }

    let is_chunked = headers
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    if is_chunked {
        Some(decode_chunked_body(body))
    } else {
        Some(body.trim().to_string())
    }
}

pub fn decode_chunked_body(raw: &str) -> String {
    let mut result = String::new();
    let mut rest = raw;
    while let Some((len_line, after_len)) = rest.split_once("\r\n") {
        let len_hex = len_line.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(len_hex, 16) else {
            break;
        };
        if chunk_len == 0 {
            break;
        }
        if after_len.len() < chunk_len {
            result.push_str(after_len);
            break;
        }
        result.push_str(&after_len[..chunk_len]);
        rest = after_len[chunk_len..].trim_start_matches("\r\n");
    }
    result
}

pub fn parse_port_from_local_endpoint(endpoint: &str) -> u16 {
    endpoint
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .and_then(|host_port| host_port.rsplit_once(':'))
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .unwrap_or(11434)
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaTagItem>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagItem {
    name: String,
    #[serde(default)]
    size: u64,
    details: Option<OllamaTagDetails>,
}

#[derive(Debug, Deserialize)]
struct OllamaTagDetails {
    family: Option<String>,
    parameter_size: Option<String>,
    quantization_level: Option<String>,
}

pub fn probe_ollama_models(endpoint: &str) -> Option<Vec<OllamaModelInfo>> {
    let port = parse_port_from_local_endpoint(endpoint);
    let body = http_get_loopback_json(port, "/api/tags", 2000)?;
    let parsed: OllamaTagsResponse = serde_json::from_str(&body).ok()?;
    Some(
        parsed
            .models
            .into_iter()
            .map(|m| OllamaModelInfo {
                name: m.name,
                size_bytes: m.size,
                family: m.details.as_ref().and_then(|d| d.family.clone()),
                parameter_size: m.details.as_ref().and_then(|d| d.parameter_size.clone()),
                quantization: m
                    .details
                    .as_ref()
                    .and_then(|d| d.quantization_level.clone()),
            })
            .collect(),
    )
}

pub fn probe_where_exe(binary: &str) -> Option<String> {
    let out = run_command_timeout("where.exe", &[binary], None, 2500)?;
    if !out.success {
        return None;
    }
    out.stdout
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && Path::new(line).exists())
        .map(str::to_string)
}

pub fn probe_version_line(program: &str, args: &[&str], timeout_ms: u64) -> Option<String> {
    let out = run_command_timeout(program, args, None, timeout_ms)?;
    let combined = if out.stdout.trim().is_empty() {
        out.stderr
    } else {
        out.stdout
    };
    combined
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

pub struct WindowsHardwareDetails {
    pub os_caption: Option<String>,
    pub os_version: Option<String>,
    pub virtualization_firmware: Option<bool>,
    pub hypervisor_present: Option<bool>,
    pub webview2_version: Option<String>,
    pub gpus: Vec<GpuInfo>,
}

/// Probes Windows OS version, WebView2 runtime, GPU adapters, and virtualization natively via
/// `advapi32.dll` Registry APIs and `kernel32.dll` (`IsProcessorFeaturePresent`).
/// Spawns ZERO hidden `powershell.exe` subprocesses (eliminates AV behavioral heuristic triggers).
#[cfg(target_os = "windows")]
pub fn probe_windows_hardware() -> WindowsHardwareDetails {
    use std::ffi::c_void;
    use std::ptr;

    type Hkey = *mut c_void;
    const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002usize as Hkey;
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;
    const KEY_READ: u32 = 0x20019;
    const KEY_WOW64_64KEY: u32 = 0x0100;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;
    const REG_QWORD: u32 = 11;
    const PF_VIRT_FIRMWARE_ENABLED: u32 = 21;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: Hkey,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut Hkey,
        ) -> i32;
        fn RegQueryValueExW(
            h_key: Hkey,
            lp_value_name: *const u16,
            lp_reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        fn RegCloseKey(h_key: Hkey) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn IsProcessorFeaturePresent(processor_feature: u32) -> i32;
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn reg_read_string(root: Hkey, subkey: &str, value_name: &str) -> Option<String> {
        let mut hkey: Hkey = ptr::null_mut();
        let sub_w = to_wide(subkey);
        let rc = unsafe {
            RegOpenKeyExW(
                root,
                sub_w.as_ptr(),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if rc != 0 || hkey.is_null() {
            return None;
        }
        let val_w = to_wide(value_name);
        let mut val_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let rc1 = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                ptr::null_mut(),
                &mut byte_len,
            )
        };
        let result =
            if rc1 == 0 && byte_len > 0 && (val_type == REG_SZ || val_type == REG_EXPAND_SZ) {
                let mut buf = vec![0u8; byte_len as usize];
                let rc2 = unsafe {
                    RegQueryValueExW(
                        hkey,
                        val_w.as_ptr(),
                        ptr::null_mut(),
                        &mut val_type,
                        buf.as_mut_ptr(),
                        &mut byte_len,
                    )
                };
                if rc2 == 0 {
                    let words: Vec<u16> = buf
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]))
                        .collect();
                    let s = String::from_utf16_lossy(&words)
                        .trim_end_matches('\0')
                        .trim()
                        .to_string();
                    if s.is_empty() {
                        None
                    } else {
                        Some(s)
                    }
                } else {
                    None
                }
            } else {
                None
            };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        result
    }

    fn reg_read_u64(root: Hkey, subkey: &str, value_name: &str) -> Option<u64> {
        let mut hkey: Hkey = ptr::null_mut();
        let sub_w = to_wide(subkey);
        let rc = unsafe {
            RegOpenKeyExW(
                root,
                sub_w.as_ptr(),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if rc != 0 || hkey.is_null() {
            return None;
        }
        let val_w = to_wide(value_name);
        let mut val_type: u32 = 0;
        let mut buf = [0u8; 8];
        let mut byte_len: u32 = 8;
        let rc2 = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                buf.as_mut_ptr(),
                &mut byte_len,
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        if rc2 != 0 {
            return None;
        }
        match val_type {
            REG_QWORD if byte_len >= 8 => Some(u64::from_le_bytes(buf)),
            REG_DWORD if byte_len >= 4 => {
                Some(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as u64)
            }
            _ => None,
        }
    }

    let nt_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product_name = reg_read_string(HKEY_LOCAL_MACHINE, nt_key, "ProductName");
    let current_build = reg_read_string(HKEY_LOCAL_MACHINE, nt_key, "CurrentBuildNumber")
        .or_else(|| reg_read_string(HKEY_LOCAL_MACHINE, nt_key, "CurrentBuild"));
    let display_ver = reg_read_string(HKEY_LOCAL_MACHINE, nt_key, "DisplayVersion");
    let build_num: u32 = current_build
        .as_deref()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    let os_caption = product_name.map(|p| {
        if build_num >= 22000 && p.contains("Windows 10") {
            p.replace("Windows 10", "Windows 11")
        } else {
            p
        }
    });
    let os_version = match (current_build, display_ver) {
        (Some(b), Some(d)) => Some(format!("10.0.{b} ({d})")),
        (Some(b), None) => Some(format!("10.0.{b}")),
        _ => None,
    };

    let wv2_sub =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let wv2_cu = r"Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let webview2_version = reg_read_string(HKEY_LOCAL_MACHINE, wv2_sub, "pv")
        .or_else(|| reg_read_string(HKEY_CURRENT_USER, wv2_cu, "pv"));

    let mut gpus = Vec::new();
    for idx in 0..8 {
        let sub = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{idx:04}"
        );
        if let Some(name) = reg_read_string(HKEY_LOCAL_MACHINE, &sub, "DriverDesc") {
            let driver = reg_read_string(HKEY_LOCAL_MACHINE, &sub, "DriverVersion");
            let ram_bytes =
                reg_read_u64(HKEY_LOCAL_MACHINE, &sub, "HardwareInformation.qwMemorySize").or_else(
                    || reg_read_u64(HKEY_LOCAL_MACHINE, &sub, "HardwareInformation.MemorySize"),
                );
            let adapter_ram_mb = ram_bytes.map(|b| b / (1024 * 1024));
            gpus.push(GpuInfo {
                name,
                driver_version: driver,
                adapter_ram_mb,
            });
        }
    }

    let virt_enabled = unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) != 0 };
    let hypervisor_present = Some(
        virt_enabled
            || Path::new(r"C:\Windows\System32\hvix64.exe").is_file()
            || Path::new(r"C:\Windows\System32\vmcompute.exe").is_file(),
    );

    WindowsHardwareDetails {
        os_caption,
        os_version,
        virtualization_firmware: Some(virt_enabled),
        hypervisor_present,
        webview2_version,
        gpus,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn probe_windows_hardware() -> WindowsHardwareDetails {
    WindowsHardwareDetails {
        os_caption: None,
        os_version: None,
        virtualization_firmware: None,
        hypervisor_present: None,
        webview2_version: None,
        gpus: Vec::new(),
    }
}

pub fn probe_wsl_distros() -> (bool, Vec<WslDistroInfo>) {
    let Some(out) = run_command_timeout("wsl.exe", &["-l", "-v"], None, 4500) else {
        return (false, Vec::new());
    };
    if !out.success {
        return (false, Vec::new());
    }

    let mut distros = Vec::new();
    for line in out.stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("NAME") {
            continue;
        }
        let is_default = trimmed.starts_with('*');
        let cleaned = trimmed.trim_start_matches('*').trim();
        let parts: Vec<&str> = cleaned.split_whitespace().collect();
        if parts.len() >= 3 {
            let name = parts[0].to_string();
            let state = parts[1].to_string();
            let version = parts[2].parse::<u8>().unwrap_or(2);
            distros.push(WslDistroInfo {
                name,
                state,
                version,
                is_default,
            });
        }
    }
    (!distros.is_empty(), distros)
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct WslToolProbeEntry {
    #[serde(default)]
    pub installed: bool,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub working: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct WslSnapshot {
    #[serde(default)]
    pub reachable: bool,
    #[serde(default)]
    pub home_dir: Option<String>,
    #[serde(default)]
    pub controller_path: Option<String>,
    #[serde(default)]
    pub controller_mode: Option<String>,
    #[serde(default)]
    pub controller_working: bool,
    #[serde(default)]
    pub engine_path: Option<String>,
    #[serde(default)]
    pub engine_working: bool,
    #[serde(default)]
    pub ghidra_home: Option<String>,
    #[serde(default)]
    pub ghidra_secondary: Option<String>,
    #[serde(default)]
    pub tools: HashMap<String, WslToolProbeEntry>,
}

/// Validates WSL distribution name to prevent argument injection.
pub fn is_safe_wsl_distro_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Single consolidated read-only WSL2 inventory probe (completes in < 1s; never modifies REA).
pub fn probe_wsl_environment(distro: &str) -> WslSnapshot {
    if !is_safe_wsl_distro_name(distro) {
        return WslSnapshot::default();
    }

    let py_probe = r#"
import json, os, shutil, subprocess

home = os.path.expanduser("~")
extra_bins = [os.path.join(home, ".npm-global", "bin"), os.path.join(home, ".local", "bin")]
env = os.environ.copy()
env["PATH"] = ":".join(extra_bins) + ":" + env.get("PATH", "")

def probe_bin(cmd, args):
    p = shutil.which(cmd, path=env["PATH"])
    if not p:
        return {"installed": False, "path": None, "version": None, "working": False}
    try:
        r = subprocess.run([p] + args, capture_output=True, text=True, timeout=3, env=env)
        out = (r.stdout or r.stderr or "").strip().splitlines()
        ver = out[0].strip() if out else None
        return {"installed": True, "path": p, "version": ver, "working": r.returncode == 0}
    except Exception as e:
        return {"installed": True, "path": p, "version": None, "working": False, "error": str(e)}

tools = {
    "python_wsl": probe_bin("python3", ["--version"]),
    "node_wsl": probe_bin("node", ["--version"]),
    "java_wsl": probe_bin("java", ["-version"]),
    "gcc_wsl": probe_bin("gcc", ["--version"]),
    "cmake_wsl": probe_bin("cmake", ["--version"]),
    "ninja_wsl": probe_bin("ninja", ["--version"]),
    "mingw_gcc": probe_bin("x86_64-w64-mingw32-gcc", ["--version"]),
    "mingw_gxx": probe_bin("x86_64-w64-mingw32-g++", ["--version"]),
    "rea_cli": probe_bin("rea", ["--version"]),
    "opencode_cli": probe_bin("opencode", ["--version"]),
}

# Ghidra detection (respect GHIDRA_HOME, ~/tools/ghidra*, and /opt/ghidra)
ghidra_candidates = []
for cand in [os.environ.get("GHIDRA_HOME"), os.environ.get("GHIDRA_INSTALL_DIR"), "/opt/ghidra"]:
    if cand and os.path.isdir(cand):
        ghidra_candidates.append(cand)
tools_dir = os.path.join(home, "tools")
if os.path.isdir(tools_dir):
    for entry in sorted(os.listdir(tools_dir), reverse=True):
        if "ghidra" in entry.lower():
            full = os.path.join(tools_dir, entry)
            if os.path.isdir(full) and full not in ghidra_candidates:
                ghidra_candidates.insert(0, full)

def ghidra_ver(gpath):
    prop = os.path.join(gpath, "Ghidra", "application.properties")
    if not os.path.isfile(prop):
        return None
    for line in open(prop, encoding="utf-8", errors="ignore"):
        if line.startswith("application.version="):
            return line.split("=", 1)[1].strip()
    return None

ghidra_primary = ghidra_candidates[0] if ghidra_candidates else None
ghidra_secondary = ghidra_candidates[1] if len(ghidra_candidates) > 1 else None
if ghidra_primary:
    gv = ghidra_ver(ghidra_primary)
    headless = os.path.join(ghidra_primary, "support", "analyzeHeadless")
    tools["ghidra"] = {
        "installed": True,
        "path": ghidra_primary,
        "version": gv,
        "working": os.path.isfile(headless) and tools["java_wsl"]["working"],
        "error": None if tools["java_wsl"]["working"] else "Java runtime unavailable in WSL"
    }
else:
    tools["ghidra"] = {"installed": False, "path": None, "version": None, "working": False}

ctrl_path = "/opt/rea-controller/controller.py"
ctrl_mode = None
ctrl_ok = False
if os.path.isfile(ctrl_path):
    try:
        r = subprocess.run(["python3", ctrl_path, "status"], capture_output=True, text=True, timeout=3)
        if r.returncode == 0:
            data = json.loads(r.stdout)
            ctrl_mode = data.get("mode")
            ctrl_ok = True
    except Exception:
        pass

engine_candidates = [
    os.path.join(home, "rea-test", "autopilot", "engine", "rea_autopilot.py"),
]
engine_path = next((p for p in engine_candidates if os.path.isfile(p)), None)
engine_ok = False
if engine_path:
    try:
        r = subprocess.run(["python3", engine_path, "--help"], capture_output=True, text=True, timeout=3)
        engine_ok = r.returncode == 0
    except Exception:
        pass

print(json.dumps({
    "reachable": True,
    "home_dir": home,
    "controller_path": ctrl_path if os.path.isfile(ctrl_path) else None,
    "controller_mode": ctrl_mode,
    "controller_working": ctrl_ok,
    "engine_path": engine_path,
    "engine_working": engine_ok,
    "ghidra_home": ghidra_primary,
    "ghidra_secondary": ghidra_secondary,
    "tools": tools,
}))
"#;

    // Wake WSL2 first using Stdio::null() so wslhost.exe never inherits stdout/stderr pipes
    let _ = wake_wsl_distro(distro);

    let out = run_command_timeout(
        "wsl.exe",
        &["-d", distro, "--exec", "python3", "-"],
        Some(py_probe.as_bytes()),
        20_000,
    );

    if let Some(res) = out {
        if res.success {
            if let Ok(snap) = serde_json::from_str::<WslSnapshot>(res.stdout.trim()) {
                return snap;
            }
        }
    }
    WslSnapshot::default()
}

/// Safely wakes a stopped WSL2 distribution (`wsl.exe -d <distro> --exec /bin/true`) using
/// null stdio so the background `wslhost.exe` daemon never inherits pipe write handles.
pub fn wake_wsl_distro(distro: &str) -> Result<(), String> {
    if !is_safe_wsl_distro_name(distro) {
        return Err(format!("Invalid WSL distribution name '{distro}'."));
    }
    let mut cmd = Command::new("wsl.exe");
    cmd.args(["-d", distro, "--exec", "/bin/true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn wsl.exe to wake '{distro}': {e}"))?;

    let start = Instant::now();
    let timeout = Duration::from_millis(25_000);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => {
                return Err(format!(
                    "WSL2 '{distro}' wake probe exited with code {}.",
                    status.code().unwrap_or(-1)
                ));
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "WSL2 '{distro}' did not respond within 25 seconds."
                    ));
                }
                std::thread::sleep(Duration::from_millis(30));
            }
            Err(e) => {
                let _ = child.kill();
                return Err(format!(
                    "Failed waiting for WSL2 '{distro}' wake probe: {e}"
                ));
            }
        }
    }
}

/// Searches standard official Windows installation locations for a CLI tool if PATH is incomplete.
pub fn find_known_windows_tool_path(tool_id: &str) -> Option<String> {
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let user_prof = std::env::var("USERPROFILE").unwrap_or_default();
    let candidates: Vec<PathBuf> = match tool_id {
        "git-win" => vec![
            PathBuf::from(r"C:\Program Files\Git\cmd\git.exe"),
            PathBuf::from(r"C:\Program Files (x86)\Git\cmd\git.exe"),
            PathBuf::from(&local_app).join(r"Programs\Git\cmd\git.exe"),
        ],
        "node-win" => vec![
            PathBuf::from(r"C:\Program Files\nodejs\node.exe"),
            PathBuf::from(&local_app).join(r"Programs\nodejs\node.exe"),
        ],
        "python-win" => vec![
            PathBuf::from(&local_app).join(r"Programs\Python\Python313\python.exe"),
            PathBuf::from(&local_app).join(r"Programs\Python\Python312\python.exe"),
            PathBuf::from(&local_app).join(r"Programs\Python\Python311\python.exe"),
            PathBuf::from(r"C:\Python312\python.exe"),
        ],
        "rust-cargo" => vec![PathBuf::from(&user_prof).join(r".cargo\bin\rustc.exe")],
        "ollama-runtime" => vec![PathBuf::from(&local_app).join(r"Programs\Ollama\ollama.exe")],
        "winget" => vec![PathBuf::from(&local_app).join(r"Microsoft\WindowsApps\winget.exe")],
        _ => vec![],
    };
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
}

#[derive(Debug, Clone, Deserialize)]
pub struct SandboxManifestEntry {
    pub path: Option<String>,
    pub version: Option<String>,
    pub frida_version: Option<String>,
    pub disk_bytes: Option<u64>,
    pub signature_status: Option<String>,
}

/// Reads existing portable tool manifest (e.g. D:\REA-Sandbox\Tools\installed_tools_manifest.json) read-only.
pub fn probe_sandbox_manifest(
    extra_dirs: &[String],
) -> (Option<PathBuf>, HashMap<String, SandboxManifestEntry>) {
    let mut candidates: Vec<PathBuf> = extra_dirs.iter().map(PathBuf::from).collect();
    candidates.push(PathBuf::from("D:\\REA-Sandbox"));
    candidates.push(PathBuf::from("C:\\REA-Sandbox"));

    for dir in candidates {
        let manifest = dir.join("Tools").join("installed_tools_manifest.json");
        if manifest.is_file() {
            if let Ok(raw) = std::fs::read_to_string(&manifest) {
                let cleaned = raw.trim_start_matches('\u{FEFF}');
                if let Ok(parsed) =
                    serde_json::from_str::<HashMap<String, SandboxManifestEntry>>(cleaned)
                {
                    return (Some(dir), parsed);
                }
            }
            return (Some(dir), HashMap::new());
        } else if dir.is_dir() && dir.join("REA-Automated.wsb").is_file() {
            return (Some(dir), HashMap::new());
        }
    }
    (None, HashMap::new())
}

pub fn probe_vs_build_tools() -> Option<(String, String)> {
    let vswhere =
        Path::new("C:\\Program Files (x86)\\Microsoft Visual Studio\\Installer\\vswhere.exe");
    if vswhere.is_file() {
        let name = probe_version_line(
            &vswhere.to_string_lossy(),
            &["-products", "*", "-latest", "-property", "displayName"],
            3000,
        );
        let path = probe_version_line(
            &vswhere.to_string_lossy(),
            &["-products", "*", "-latest", "-property", "installationPath"],
            3000,
        );
        if let (Some(n), Some(p)) = (name, path) {
            return Some((n, p));
        }
    }
    for candidate in [
        "C:\\Program Files\\Microsoft Visual Studio\\2022\\BuildTools",
        "C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools",
    ] {
        if Path::new(candidate).is_dir() {
            return Some((
                "Visual Studio 2022 Build Tools".to_string(),
                candidate.to_string(),
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_wsl_distro_names() {
        assert!(is_safe_wsl_distro_name("Ubuntu"));
        assert!(is_safe_wsl_distro_name("Ubuntu-24.04"));
        assert!(!is_safe_wsl_distro_name("Ubuntu; rm -rf /"));
        assert!(!is_safe_wsl_distro_name(""));
    }

    #[test]
    fn parses_local_endpoint_port() {
        assert_eq!(
            parse_port_from_local_endpoint("http://127.0.0.1:11434"),
            11434
        );
        assert_eq!(
            parse_port_from_local_endpoint("http://localhost:8080/api"),
            8080
        );
        assert_eq!(parse_port_from_local_endpoint("invalid"), 11434);
    }

    #[test]
    fn decodes_chunked_http_body() {
        let raw = "4\r\n{\"a\"\r\n3\r\n:1}\r\n0\r\n\r\n";
        assert_eq!(decode_chunked_body(raw), "{\"a\":1}");
    }

    #[test]
    fn parses_utf8_bom_sandbox_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let tools_dir = dir.path().join("Tools");
        std::fs::create_dir_all(&tools_dir).unwrap();
        let manifest_path = tools_dir.join("installed_tools_manifest.json");
        let bom_json = "\u{FEFF}{\"diec\":{\"version\":\"die 4.0.0\",\"path\":\"C:\\\\diec.exe\",\"disk_bytes\":1234}}";
        std::fs::write(&manifest_path, bom_json).unwrap();

        let (found_dir, map) = probe_sandbox_manifest(&[dir.path().to_string_lossy().to_string()]);
        assert!(found_dir.is_some());
        assert_eq!(
            map.get("diec").and_then(|e| e.version.as_deref()),
            Some("die 4.0.0")
        );
    }
}
