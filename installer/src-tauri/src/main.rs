#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

// Embedded compressed Antibits executable & verified SHA-256 generated during release build
const PAYLOAD_GZ: &[u8] = include_bytes!("../payload/antibits.exe.gz");
const EXPECTED_EXE_SHA256: &str = include_str!("../payload/antibits.sha256");

const APP_NAME: &str = "Antibits";
const APP_VERSION: &str = "0.1.0";
const APP_PUBLISHER: &str = "PeerG";
const APP_URL: &str = "https://github.com/avda-d-elaha/Antibits";

struct InstallerState {
    cancel_flag: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallerDefaults {
    default_install_dir: String,
    payload_size_mb: u64,
    version: String,
    publisher: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallOptions {
    install_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu_shortcut: bool,
    accepted_license: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    percent: u8,
    message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallResult {
    install_dir: String,
    executable_path: String,
    uninstaller_path: String,
    sha256: String,
}

fn default_user_install_dir() -> PathBuf {
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let p = PathBuf::from(local_app_data)
            .join("Programs")
            .join(APP_NAME);
        return p;
    }
    directories::UserDirs::new()
        .map(|u| {
            u.home_dir()
                .join("AppData")
                .join("Local")
                .join("Programs")
                .join(APP_NAME)
        })
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files\Antibits"))
}

fn validate_install_dir(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Please choose a valid installation directory.".to_string());
    }
    if trimmed.contains('\0') || trimmed.contains("..") {
        return Err(
            "Installation path must not contain null characters or '..' traversal.".to_string(),
        );
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err("Installation directory must be an absolute path (e.g., C:\\Users\\You\\AppData\\Local\\Programs\\Antibits).".to_string());
    }
    Ok(path)
}

#[tauri::command]
fn get_installer_defaults() -> InstallerDefaults {
    InstallerDefaults {
        default_install_dir: default_user_install_dir().to_string_lossy().to_string(),
        payload_size_mb: 19,
        version: APP_VERSION.to_string(),
        publisher: APP_PUBLISHER.to_string(),
    }
}

#[tauri::command]
fn pick_install_directory(app: AppHandle, current_dir: String) -> Option<String> {
    let mut builder = app
        .dialog()
        .file()
        .set_title("Choose Antibits Installation Directory");
    let current = PathBuf::from(current_dir.trim());
    if current.is_dir() {
        builder = builder.set_directory(current);
    } else if let Some(parent) = current.parent() {
        if parent.is_dir() {
            builder = builder.set_directory(parent);
        }
    }
    builder
        .blocking_pick_folder()
        .and_then(|fp| fp.into_path().ok())
        .map(|p| {
            // If user picked a parent directory like "C:\Tools", append "Antibits" cleanly unless already named Antibits
            let already_named = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.eq_ignore_ascii_case("Antibits"))
                .unwrap_or(false);
            let final_dir = if already_named { p } else { p.join("Antibits") };
            final_dir.to_string_lossy().to_string()
        })
}

#[tauri::command]
fn cancel_installation(state: State<'_, InstallerState>) {
    state.cancel_flag.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn minimize_installer(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.minimize();
    }
}

#[tauri::command]
fn close_installer(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn launch_installed_antibits(executable_path: String) -> Result<(), String> {
    let exe = PathBuf::from(&executable_path);
    if !exe.is_file() {
        return Err(format!(
            "Installed executable not found at {executable_path}"
        ));
    }
    Command::new(&exe)
        .spawn()
        .map_err(|e| format!("Failed to launch Antibits: {e}"))?;
    Ok(())
}

fn emit_progress(app: &AppHandle, percent: u8, message: &str) {
    let _ = app.emit(
        "installer://progress",
        ProgressEvent {
            percent,
            message: message.to_string(),
        },
    );
}

#[tauri::command]
async fn run_installation(
    options: InstallOptions,
    app: AppHandle,
    state: State<'_, InstallerState>,
) -> Result<InstallResult, String> {
    if !options.accepted_license {
        return Err("You must accept the GNU AGPL-3.0 License and Legal Safety Disclaimer before installing.".to_string());
    }
    let install_dir = validate_install_dir(&options.install_dir)?;
    state.cancel_flag.store(false, Ordering::SeqCst);
    let cancel = Arc::clone(&state.cancel_flag);

    tauri::async_runtime::spawn_blocking(move || {
        let check_cancel = || -> Result<(), String> {
            if cancel.load(Ordering::SeqCst) {
                Err("Installation cancelled by user.".to_string())
            } else {
                Ok(())
            }
        };

        emit_progress(&app, 8, "Verifying embedded package integrity...");
        check_cancel()?;

        let expected_hash = EXPECTED_EXE_SHA256.trim().to_ascii_lowercase();
        if expected_hash.len() != 64 {
            return Err("Embedded installer package integrity metadata is invalid.".to_string());
        }

        emit_progress(&app, 16, "Preparing installation directory...");
        fs::create_dir_all(&install_dir)
            .map_err(|e| format!("Could not create directory '{}': {e}. Try choosing a folder under your user profile.", install_dir.display()))?;
        check_cancel()?;

        let target_exe = install_dir.join("antibits.exe");
        let tmp_exe = install_dir.join("antibits.exe.installing");

        emit_progress(&app, 22, "Extracting Antibits core executable...");
        let mut decoder = GzDecoder::new(PAYLOAD_GZ);
        let mut out_file = File::create(&tmp_exe)
            .map_err(|e| format!("Could not write to '{}': {e}", tmp_exe.display()))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut total_written: u64 = 0;
        let est_total: u64 = 19_500_000;
        let mut last_pct: u8 = 22;

        loop {
            if cancel.load(Ordering::SeqCst) {
                drop(out_file);
                let _ = fs::remove_file(&tmp_exe);
                return Err("Installation cancelled by user.".to_string());
            }
            let n = decoder
                .read(&mut buf)
                .map_err(|e| format!("Package decompression error: {e}"))?;
            if n == 0 {
                break;
            }
            out_file
                .write_all(&buf[..n])
                .map_err(|e| format!("Disk write error: {e}"))?;
            hasher.update(&buf[..n]);
            total_written += n as u64;

            let ratio = (total_written as f64 / est_total as f64).min(1.0);
            let pct = 22u8.saturating_add((ratio * 56.0) as u8).min(78);
            if pct > last_pct {
                last_pct = pct;
                emit_progress(&app, pct, "Extracting core modules...");
            }
        }
        out_file.flush().map_err(|e| format!("Flush failed: {e}"))?;
        drop(out_file);

        emit_progress(&app, 82, "Verifying extracted binary SHA-256...");
        let actual_hash: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if actual_hash != expected_hash {
            let _ = fs::remove_file(&tmp_exe);
            return Err(format!(
                "SHA-256 verification failed (expected {expected_hash}, got {actual_hash})."
            ));
        }

        if target_exe.exists() {
            fs::remove_file(&target_exe).map_err(|e| {
                let _ = fs::remove_file(&tmp_exe);
                format!("Could not replace existing antibits.exe (close Antibits if running): {e}")
            })?;
        }
        fs::rename(&tmp_exe, &target_exe)
            .map_err(|e| format!("Failed finalizing antibits.exe: {e}"))?;
        check_cancel()?;

        emit_progress(&app, 88, "Registering uninstaller and Windows metadata...");
        let uninstaller_path = install_dir.join("Uninstall-Antibits.exe");
        if let Ok(current_setup_exe) = std::env::current_exe() {
            if current_setup_exe != uninstaller_path {
                let _ = fs::copy(&current_setup_exe, &uninstaller_path);
            }
        }

        register_windows_uninstall(&install_dir, &target_exe, &uninstaller_path, total_written / 1024)?;
        check_cancel()?;

        emit_progress(&app, 94, "Creating shortcuts...");
        if options.create_start_menu_shortcut {
            if let Some(start_lnk) = start_menu_shortcut_path() {
                if let Some(parent) = start_lnk.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = create_windows_shortcut(&target_exe, &install_dir, &start_lnk, "Antibits — Authorized Software Analysis & Clean-Room Workstation (PeerG)");
            }
        }
        if options.create_desktop_shortcut {
            if let Some(desk_lnk) = desktop_shortcut_path() {
                let _ = create_windows_shortcut(&target_exe, &install_dir, &desk_lnk, "Antibits — Founded & Developed by PeerG");
            }
        }

        emit_progress(&app, 100, "Installation completed successfully.");
        Ok(InstallResult {
            install_dir: install_dir.to_string_lossy().to_string(),
            executable_path: target_exe.to_string_lossy().to_string(),
            uninstaller_path: uninstaller_path.to_string_lossy().to_string(),
            sha256: actual_hash,
        })
    })
    .await
    .map_err(|e| format!("Installer task failed: {e}"))?
}

fn start_menu_shortcut_path() -> Option<PathBuf> {
    std::env::var("APPDATA").ok().map(|d| {
        PathBuf::from(d)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Antibits.lnk")
    })
}

fn desktop_shortcut_path() -> Option<PathBuf> {
    directories::UserDirs::new().and_then(|u| u.desktop_dir().map(|d| d.join("Antibits.lnk")))
}

#[cfg(target_os = "windows")]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Registers clean HKCU Uninstall entry via native Win32 `advapi32.dll` (zero PowerShell/reg.exe).
#[cfg(target_os = "windows")]
fn register_windows_uninstall(
    install_dir: &Path,
    exe_path: &Path,
    uninstaller_path: &Path,
    estimated_kb: u64,
) -> Result<(), String> {
    use std::ffi::c_void;
    use std::ptr;

    type Hkey = *mut c_void;
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;
    const KEY_WRITE: u32 = 0x20006;
    const REG_SZ: u32 = 1;
    const REG_DWORD: u32 = 4;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegCreateKeyExW(
            h_key: Hkey,
            lp_sub_key: *const u16,
            reserved: u32,
            lp_class: *const u16,
            dw_options: u32,
            sam_desired: u32,
            lp_security_attributes: *mut c_void,
            phk_result: *mut Hkey,
            lpdw_disposition: *mut u32,
        ) -> i32;
        fn RegSetValueExW(
            h_key: Hkey,
            lp_value_name: *const u16,
            reserved: u32,
            dw_type: u32,
            lp_data: *const u8,
            cb_data: u32,
        ) -> i32;
        fn RegCloseKey(h_key: Hkey) -> i32;
    }

    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Antibits");
    let mut hkey: Hkey = ptr::null_mut();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            ptr::null(),
            0,
            KEY_WRITE,
            ptr::null_mut(),
            &mut hkey,
            ptr::null_mut(),
        )
    };
    if rc != 0 || hkey.is_null() {
        return Err(format!(
            "Failed writing HKCU Uninstall registry key (rc={rc})."
        ));
    }

    let set_sz = |name: &str, val: &str| {
        let wn = to_wide(name);
        let wv = to_wide(val);
        unsafe {
            let _ = RegSetValueExW(
                hkey,
                wn.as_ptr(),
                0,
                REG_SZ,
                wv.as_ptr() as *const u8,
                (wv.len() * 2) as u32,
            );
        }
    };
    let set_dword = |name: &str, val: u32| {
        let wn = to_wide(name);
        let bytes = val.to_le_bytes();
        unsafe {
            let _ = RegSetValueExW(hkey, wn.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4);
        }
    };

    set_sz("DisplayName", APP_NAME);
    set_sz("DisplayVersion", APP_VERSION);
    set_sz("Publisher", APP_PUBLISHER);
    set_sz("URLInfoAbout", APP_URL);
    set_sz("InstallLocation", &install_dir.to_string_lossy());
    set_sz("DisplayIcon", &format!("{},0", exe_path.to_string_lossy()));
    set_sz(
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstaller_path.to_string_lossy()),
    );
    set_dword("EstimatedSize", estimated_kb as u32);
    set_dword("NoModify", 1);
    set_dword("NoRepair", 1);

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn register_windows_uninstall(_: &Path, _: &Path, _: &Path, _: u64) -> Result<(), String> {
    Ok(())
}

/// Native Win32 COM `IShellLinkW` + `IPersistFile` `.lnk` shortcut creator (zero PowerShell/WScript).
#[cfg(target_os = "windows")]
fn create_windows_shortcut(
    target_exe: &Path,
    working_dir: &Path,
    lnk_path: &Path,
    description: &str,
) -> Result<(), String> {
    use std::ffi::c_void;
    use std::ptr;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_SHELL_LINK: Guid = Guid {
        data1: 0x00021401,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ISHELL_LINK_W: Guid = Guid {
        data1: 0x000214F9,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IPERSIST_FILE: Guid = Guid {
        data1: 0x0000010B,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const CLSCTX_INPROC_SERVER: u32 = 1;

    #[repr(C)]
    struct IShellLinkWVtbl {
        query_interface:
            unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_path: *const c_void,
        get_id_list: *const c_void,
        set_id_list: *const c_void,
        get_description: *const c_void,
        set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
        get_working_directory: *const c_void,
        set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
        get_arguments: *const c_void,
        set_arguments: *const c_void,
        get_hotkey: *const c_void,
        set_hotkey: *const c_void,
        get_show_cmd: *const c_void,
        set_show_cmd: *const c_void,
        get_icon_location: *const c_void,
        set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
        set_relative_path: *const c_void,
        resolve: *const c_void,
        set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    }

    #[repr(C)]
    struct IPersistFileVtbl {
        query_interface: *const c_void,
        add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_class_id: *const c_void,
        is_dirty: *const c_void,
        load: *const c_void,
        save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoUninitialize();
    }

    unsafe {
        let init_hr = CoInitializeEx(ptr::null_mut(), 2); // COINIT_APARTMENTTHREADED
        let mut sl: *mut c_void = ptr::null_mut();
        let hr = CoCreateInstance(
            &CLSID_SHELL_LINK,
            ptr::null_mut(),
            CLSCTX_INPROC_SERVER,
            &IID_ISHELL_LINK_W,
            &mut sl,
        );
        if hr < 0 || sl.is_null() {
            if init_hr >= 0 {
                CoUninitialize();
            }
            return Err(format!("CoCreateInstance(IShellLinkW) failed: 0x{hr:08x}"));
        }

        let vtbl = *(sl as *const *const IShellLinkWVtbl);
        let exe_w = to_wide(&target_exe.to_string_lossy());
        let dir_w = to_wide(&working_dir.to_string_lossy());
        let desc_w = to_wide(description);
        let lnk_w = to_wide(&lnk_path.to_string_lossy());

        let _ = ((*vtbl).set_path)(sl, exe_w.as_ptr());
        let _ = ((*vtbl).set_working_directory)(sl, dir_w.as_ptr());
        let _ = ((*vtbl).set_description)(sl, desc_w.as_ptr());
        let _ = ((*vtbl).set_icon_location)(sl, exe_w.as_ptr(), 0);

        let mut pf: *mut c_void = ptr::null_mut();
        let qi_hr = ((*vtbl).query_interface)(sl, &IID_IPERSIST_FILE, &mut pf);
        let mut save_hr = -1;
        if qi_hr >= 0 && !pf.is_null() {
            let pf_vtbl = *(pf as *const *const IPersistFileVtbl);
            save_hr = ((*pf_vtbl).save)(pf, lnk_w.as_ptr(), 1);
            ((*pf_vtbl).release)(pf);
        }
        ((*vtbl).release)(sl);
        if init_hr >= 0 {
            CoUninitialize();
        }
        if save_hr < 0 {
            return Err(format!("IPersistFile::Save failed: 0x{save_hr:08x}"));
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn create_windows_shortcut(_: &Path, _: &Path, _: &Path, _: &str) -> Result<(), String> {
    Ok(())
}

/// Clean silent/CLI uninstall triggered via Windows Add/Remove Programs (`Uninstall-Antibits.exe --uninstall`).
/// Removes antibits.exe, shortcuts, and HKCU Uninstall registry key while preserving user projects & DB.
#[cfg(target_os = "windows")]
fn run_uninstall_mode() {
    use std::ffi::c_void;
    type Hkey = *mut c_void;
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegDeleteKeyW(h_key: Hkey, lp_sub_key: *const u16) -> i32;
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let _ = fs::remove_file(dir.join("antibits.exe"));
        }
    }
    if let Some(lnk) = start_menu_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    if let Some(lnk) = desktop_shortcut_path() {
        let _ = fs::remove_file(lnk);
    }
    let subkey = to_wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Antibits");
    unsafe {
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, subkey.as_ptr());
    }
}

fn main() {
    if std::env::args().any(|a| a == "--uninstall") {
        #[cfg(target_os = "windows")]
        run_uninstall_mode();
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(InstallerState {
            cancel_flag: Arc::new(AtomicBool::new(false)),
        })
        .invoke_handler(tauri::generate_handler![
            get_installer_defaults,
            pick_install_directory,
            cancel_installation,
            minimize_installer,
            close_installer,
            run_installation,
            launch_installed_antibits,
        ])
        .run(tauri::generate_context!())
        .expect("Failed running Antibits graphical installer");
}
