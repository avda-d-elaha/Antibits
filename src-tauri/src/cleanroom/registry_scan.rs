use crate::cleanroom::types::{
    AppPathEntry, InstalledAppEntry, ModifiedAppDiff, RegistryFootprintDiff,
    RegistryFootprintSnapshot,
};
use chrono::Utc;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

/// Captures a read-only snapshot of standard Windows installed application registry metadata
/// (`Uninstall` and `App Paths` hives) via native Win32 `advapi32.dll` FFI.
/// Spawns ZERO shell or PowerShell processes and never accesses credential/secret hives.
pub fn capture_installed_apps_snapshot(label: Option<String>) -> RegistryFootprintSnapshot {
    let (mut apps, mut app_paths) = scan_windows_app_registries();
    apps.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
            .then_with(|| a.registry_key.cmp(&b.registry_key))
    });
    app_paths.sort_by(|a, b| {
        a.exe_name
            .to_ascii_lowercase()
            .cmp(&b.exe_name.to_ascii_lowercase())
    });

    let snapshot_id = format!("REG-{}", Uuid::new_v4().to_string()[..8].to_uppercase());
    let now = Utc::now();
    let label = label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Host Snapshot {}", now.format("%Y-%m-%d %H:%M:%S UTC")));

    let canonical = serde_json::json!({
        "apps": &apps,
        "appPaths": &app_paths,
    });
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string().as_bytes());
    let sha256: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    RegistryFootprintSnapshot {
        snapshot_id,
        label,
        captured_at: now,
        total_apps: apps.len(),
        total_app_paths: app_paths.len(),
        sha256,
        apps,
        app_paths,
    }
}

/// Computes an exact Before vs After registry footprint diff across two captured snapshots.
pub fn diff_registry_snapshots(
    baseline: &RegistryFootprintSnapshot,
    current: &RegistryFootprintSnapshot,
) -> RegistryFootprintDiff {
    let base_apps: HashMap<String, &InstalledAppEntry> =
        baseline.apps.iter().map(|a| (a.id.clone(), a)).collect();
    let curr_apps: HashMap<String, &InstalledAppEntry> =
        current.apps.iter().map(|a| (a.id.clone(), a)).collect();

    let mut added_apps = Vec::new();
    let mut removed_apps = Vec::new();
    let mut modified_apps = Vec::new();

    for (id, app) in &curr_apps {
        match base_apps.get(id) {
            None => added_apps.push((*app).clone()),
            Some(prev) => {
                if prev.display_version != app.display_version
                    || prev.install_location != app.install_location
                {
                    modified_apps.push(ModifiedAppDiff {
                        display_name: app.display_name.clone(),
                        registry_key: app.registry_key.clone(),
                        previous_version: prev.display_version.clone(),
                        new_version: app.display_version.clone(),
                        previous_location: prev.install_location.clone(),
                        new_location: app.install_location.clone(),
                    });
                }
            }
        }
    }
    for (id, app) in &base_apps {
        if !curr_apps.contains_key(id) {
            removed_apps.push((*app).clone());
        }
    }

    added_apps.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    removed_apps.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    modified_apps.sort_by(|a, b| a.display_name.cmp(&b.display_name));

    let base_paths: BTreeMap<String, &AppPathEntry> = baseline
        .app_paths
        .iter()
        .map(|p| (p.exe_name.to_ascii_lowercase(), p))
        .collect();
    let curr_paths: BTreeMap<String, &AppPathEntry> = current
        .app_paths
        .iter()
        .map(|p| (p.exe_name.to_ascii_lowercase(), p))
        .collect();

    let added_app_paths: Vec<AppPathEntry> = curr_paths
        .iter()
        .filter(|(k, _)| !base_paths.contains_key(*k))
        .map(|(_, v)| (*v).clone())
        .collect();
    let removed_app_paths: Vec<AppPathEntry> = base_paths
        .iter()
        .filter(|(k, _)| !curr_paths.contains_key(*k))
        .map(|(_, v)| (*v).clone())
        .collect();

    let summary = if added_apps.is_empty()
        && removed_apps.is_empty()
        && modified_apps.is_empty()
        && added_app_paths.is_empty()
        && removed_app_paths.is_empty()
    {
        "No installed application or App Paths registry changes detected between snapshots."
            .to_string()
    } else {
        format!(
            "Detected +{} added app(s), -{} removed app(s), ~{} modified app(s), +{} / -{} App Paths entries.",
            added_apps.len(),
            removed_apps.len(),
            modified_apps.len(),
            added_app_paths.len(),
            removed_app_paths.len()
        )
    };

    RegistryFootprintDiff {
        baseline_id: baseline.snapshot_id.clone(),
        baseline_label: baseline.label.clone(),
        current_id: current.snapshot_id.clone(),
        current_label: current.label.clone(),
        added_apps,
        removed_apps,
        modified_apps,
        added_app_paths,
        removed_app_paths,
        summary,
    }
}

#[cfg(target_os = "windows")]
fn scan_windows_app_registries() -> (Vec<InstalledAppEntry>, Vec<AppPathEntry>) {
    use std::ffi::c_void;
    use std::ptr;

    type Hkey = *mut c_void;
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize as Hkey;
    const HKEY_LOCAL_MACHINE: Hkey = 0x8000_0002usize as Hkey;
    const KEY_READ: u32 = 0x0002_0019;
    const KEY_WOW64_64KEY: u32 = 0x0100;
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;
    const ERROR_NO_MORE_ITEMS: i32 = 259;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            h_key: Hkey,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut Hkey,
        ) -> i32;
        fn RegEnumKeyExW(
            h_key: Hkey,
            dw_index: u32,
            lp_name: *mut u16,
            lpcch_name: *mut u32,
            lp_reserved: *mut u32,
            lp_class: *mut u16,
            lpcch_class: *mut u32,
            lpft_last_write_time: *mut c_void,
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

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn query_str(hkey: Hkey, name: &str) -> Option<String> {
        let val_w = to_wide(name);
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
        if rc1 != 0 || byte_len == 0 || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
            return None;
        }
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
        if rc2 != 0 {
            return None;
        }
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
    }

    fn query_dword(hkey: Hkey, name: &str) -> Option<u64> {
        let val_w = to_wide(name);
        let mut val_type: u32 = 0;
        let mut raw = [0u8; 4];
        let mut byte_len: u32 = 4;
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                raw.as_mut_ptr(),
                &mut byte_len,
            )
        };
        if rc == 0 && val_type == REG_DWORD && byte_len == 4 {
            Some(u32::from_le_bytes(raw) as u64)
        } else {
            None
        }
    }

    fn enum_subkeys(root: Hkey, subkey: &str) -> Vec<String> {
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
            return Vec::new();
        }

        let mut names = Vec::new();
        let mut idx = 0u32;
        loop {
            let mut buf = [0u16; 260];
            let mut len = buf.len() as u32;
            let rc_enum = unsafe {
                RegEnumKeyExW(
                    hkey,
                    idx,
                    buf.as_mut_ptr(),
                    &mut len,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            };
            if rc_enum == ERROR_NO_MORE_ITEMS || idx > 2500 {
                break;
            }
            if rc_enum == 0 && len > 0 {
                names.push(String::from_utf16_lossy(&buf[..len as usize]));
            }
            idx += 1;
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        names
    }

    let uninstall_roots: &[(Hkey, &str, &str)] = &[
        (
            HKEY_LOCAL_MACHINE,
            "HKLM",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "HKLM (WOW6432)",
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            "HKCU",
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    let mut apps = Vec::new();
    for (root, hive_label, base_path) in uninstall_roots {
        for sub in enum_subkeys(*root, base_path) {
            let full_sub = format!(r"{base_path}\{sub}");
            let mut hkey: Hkey = ptr::null_mut();
            let sub_w = to_wide(&full_sub);
            let rc = unsafe {
                RegOpenKeyExW(
                    *root,
                    sub_w.as_ptr(),
                    0,
                    KEY_READ | KEY_WOW64_64KEY,
                    &mut hkey,
                )
            };
            if rc != 0 || hkey.is_null() {
                continue;
            }
            let display_name = query_str(hkey, "DisplayName");
            if let Some(name) = display_name {
                let display_version = query_str(hkey, "DisplayVersion");
                let publisher = query_str(hkey, "Publisher");
                let install_location =
                    query_str(hkey, "InstallLocation").or_else(|| query_str(hkey, "InstallSource"));
                let estimated_size_kb = query_dword(hkey, "EstimatedSize");
                let install_date = query_str(hkey, "InstallDate");
                let uninstall_registered = query_str(hkey, "UninstallString").is_some();

                apps.push(InstalledAppEntry {
                    id: format!("{hive_label}:{sub}"),
                    hive: (*hive_label).to_string(),
                    registry_key: format!(r"{hive_label}\{full_sub}"),
                    display_name: name,
                    display_version,
                    publisher,
                    install_location,
                    estimated_size_kb,
                    install_date,
                    uninstall_registered,
                });
            }
            unsafe {
                let _ = RegCloseKey(hkey);
            }
        }
    }

    let app_paths_base = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    let mut app_paths = Vec::new();
    for sub in enum_subkeys(HKEY_LOCAL_MACHINE, app_paths_base) {
        let full_sub = format!(r"{app_paths_base}\{sub}");
        let mut hkey: Hkey = ptr::null_mut();
        let sub_w = to_wide(&full_sub);
        let rc = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                sub_w.as_ptr(),
                0,
                KEY_READ | KEY_WOW64_64KEY,
                &mut hkey,
            )
        };
        if rc != 0 || hkey.is_null() {
            continue;
        }
        if let Some(exe_path) = query_str(hkey, "") {
            let search_path = query_str(hkey, "Path");
            app_paths.push(AppPathEntry {
                exe_name: sub,
                executable_path: exe_path,
                search_path,
            });
        }
        unsafe {
            let _ = RegCloseKey(hkey);
        }
    }

    (apps, app_paths)
}

#[cfg(not(target_os = "windows"))]
fn scan_windows_app_registries() -> (Vec<InstalledAppEntry>, Vec<AppPathEntry>) {
    (Vec::new(), Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_diff_detects_added_removed_and_modified_apps() {
        let base = RegistryFootprintSnapshot {
            snapshot_id: "REG-A".into(),
            label: "Before".into(),
            captured_at: Utc::now(),
            total_apps: 2,
            total_app_paths: 1,
            sha256: "aaa".into(),
            apps: vec![
                InstalledAppEntry {
                    id: "HKLM:AppOne".into(),
                    hive: "HKLM".into(),
                    registry_key: r"HKLM\Uninstall\AppOne".into(),
                    display_name: "App One".into(),
                    display_version: Some("1.0".into()),
                    publisher: Some("Vendor".into()),
                    install_location: Some(r"C:\AppOne".into()),
                    estimated_size_kb: Some(1000),
                    install_date: None,
                    uninstall_registered: true,
                },
                InstalledAppEntry {
                    id: "HKLM:OldApp".into(),
                    hive: "HKLM".into(),
                    registry_key: r"HKLM\Uninstall\OldApp".into(),
                    display_name: "Old App".into(),
                    display_version: Some("0.9".into()),
                    publisher: None,
                    install_location: None,
                    estimated_size_kb: None,
                    install_date: None,
                    uninstall_registered: true,
                },
            ],
            app_paths: vec![AppPathEntry {
                exe_name: "old.exe".into(),
                executable_path: r"C:\Old\old.exe".into(),
                search_path: None,
            }],
        };

        let curr = RegistryFootprintSnapshot {
            snapshot_id: "REG-B".into(),
            label: "After".into(),
            captured_at: Utc::now(),
            total_apps: 2,
            total_app_paths: 1,
            sha256: "bbb".into(),
            apps: vec![
                InstalledAppEntry {
                    id: "HKLM:AppOne".into(),
                    hive: "HKLM".into(),
                    registry_key: r"HKLM\Uninstall\AppOne".into(),
                    display_name: "App One".into(),
                    display_version: Some("2.0".into()),
                    publisher: Some("Vendor".into()),
                    install_location: Some(r"C:\AppOne".into()),
                    estimated_size_kb: Some(1200),
                    install_date: None,
                    uninstall_registered: true,
                },
                InstalledAppEntry {
                    id: "HKCU:NewTool".into(),
                    hive: "HKCU".into(),
                    registry_key: r"HKCU\Uninstall\NewTool".into(),
                    display_name: "New Tool".into(),
                    display_version: Some("1.0".into()),
                    publisher: Some("Dev".into()),
                    install_location: Some(r"C:\Users\Dev\NewTool".into()),
                    estimated_size_kb: Some(500),
                    install_date: None,
                    uninstall_registered: true,
                },
            ],
            app_paths: vec![AppPathEntry {
                exe_name: "newtool.exe".into(),
                executable_path: r"C:\Users\Dev\NewTool\newtool.exe".into(),
                search_path: None,
            }],
        };

        let diff = diff_registry_snapshots(&base, &curr);
        assert_eq!(diff.added_apps.len(), 1);
        assert_eq!(diff.removed_apps.len(), 1);
        assert_eq!(diff.modified_apps.len(), 1);
        assert_eq!(diff.modified_apps[0].new_version.as_deref(), Some("2.0"));
        assert_eq!(diff.added_app_paths.len(), 1);
        assert_eq!(diff.removed_app_paths.len(), 1);
    }
}
