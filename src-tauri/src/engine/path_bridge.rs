use crate::diagnostics::AppErrorPayload;

/// Safely translates an ordinary absolute Windows drive path (`C:\...`, `D:\...`)
/// into its corresponding WSL2 mount path (`/mnt/c/...`, `/mnt/d/...`).
///
/// Rejects control characters, directory traversal (`..`), UNC/device prefixes (`\\`),
/// and relative paths. Preserves spaces and Unicode characters verbatim because
/// Antibits passes arguments via fixed-argv without invoking a shell interpreter.
pub fn win_to_wsl_path(raw_win_path: &str) -> Result<String, AppErrorPayload> {
    let trimmed = raw_win_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppErrorPayload::new(
            "ENGINE_PATH_EMPTY",
            "Target path cannot be empty.",
            "Empty Windows path supplied to WSL path translator.",
            "Select a valid project file or folder before planning or running operations.",
            false,
        ));
    }

    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppErrorPayload::new(
            "ENGINE_PATH_CONTROL_CHAR",
            "Target path contains forbidden control characters.",
            "Control character rejected before WSL path conversion.",
            "Select a normal filesystem path without control characters.",
            false,
        ));
    }

    // Strip extended-length verbatim prefix if present (\\?\C:\...)
    let cleaned = trimmed.strip_prefix(r"\\?\").unwrap_or(trimmed);

    if cleaned.starts_with(r"\\") || cleaned.starts_with("//") {
        return Err(AppErrorPayload::new(
            "ENGINE_PATH_UNC_REJECTED",
            "Network UNC and raw Windows device paths are not accepted by the WSL engine bridge.",
            format!("Rejected UNC/device path: {cleaned}"),
            "Use a local drive-letter path (e.g., D:\\REA-Sandbox\\Input\\original.dll).",
            false,
        ));
    }

    let bytes = cleaned.as_bytes();
    if bytes.len() < 3
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || (bytes[2] != b'\\' && bytes[2] != b'/')
    {
        return Err(AppErrorPayload::new(
            "ENGINE_PATH_NOT_DRIVE_ABSOLUTE",
            "An ordinary absolute Windows drive path (e.g., C:\\... or D:\\...) is required.",
            format!("Non-drive path rejected: {cleaned}"),
            "Select an absolute local file or folder path.",
            false,
        ));
    }

    let drive = (bytes[0] as char).to_ascii_lowercase();
    let rest = &cleaned[3..];
    let mut segments: Vec<&str> = Vec::new();
    for seg in rest.split(['\\', '/']) {
        if seg.is_empty() {
            continue;
        }
        if seg == "." || seg == ".." {
            return Err(AppErrorPayload::new(
                "ENGINE_PATH_TRAVERSAL_REJECTED",
                "Path traversal segments ('.' or '..') are forbidden in engine bridge calls.",
                format!("Rejected traversal segment in: {cleaned}"),
                "Provide a canonical path without relative segments.",
                false,
            ));
        }
        segments.push(seg);
    }

    if segments.is_empty() {
        Ok(format!("/mnt/{drive}"))
    } else {
        Ok(format!("/mnt/{drive}/{}", segments.join("/")))
    }
}

/// Validates a Linux/WSL path used for invoking an existing REA script or reading
/// an allowlisted REA artifact inside WSL2.
pub fn validate_wsl_posix_path(raw: &str, field_name: &str) -> Result<String, AppErrorPayload> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.starts_with('/') {
        return Err(AppErrorPayload::new(
            "ENGINE_WSL_PATH_INVALID",
            format!("{field_name} must be an absolute Linux path starting with '/'."),
            format!("Invalid WSL path for {field_name}: '{trimmed}'"),
            "Verify the configured REA controller or engine path in Settings -> Engine.",
            false,
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppErrorPayload::new(
            "ENGINE_WSL_PATH_CONTROL_CHAR",
            format!("{field_name} contains forbidden control characters."),
            format!("Control character detected in {field_name}."),
            "Update the path in Settings -> Engine.",
            false,
        ));
    }
    for seg in trimmed.split('/') {
        if seg == ".." {
            return Err(AppErrorPayload::new(
                "ENGINE_WSL_PATH_TRAVERSAL",
                format!("{field_name} must not contain parent traversal segments ('..')."),
                format!("Traversal rejected in {field_name}: '{trimmed}'"),
                "Use an explicit canonical path.",
                false,
            ));
        }
    }
    Ok(trimmed.to_string())
}

/// Validates WSL distribution name (alphanumeric, hyphen, underscore, dot).
pub fn validate_wsl_distro_name(distro: &str) -> Result<String, AppErrorPayload> {
    let trimmed = distro.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(AppErrorPayload::new(
            "ENGINE_WSL_DISTRO_INVALID",
            "WSL distribution name is invalid.",
            format!("Rejected WSL distro identifier: '{trimmed}'"),
            "Set a valid WSL distribution name (e.g., Ubuntu) in Settings -> Engine.",
            false,
        ));
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ordinary_spaces_and_unicode_windows_paths() {
        assert_eq!(
            win_to_wsl_path(r"D:\REA-Sandbox\Input\original.dll").unwrap(),
            "/mnt/d/REA-Sandbox/Input/original.dll"
        );
        assert_eq!(
            win_to_wsl_path(r"C:\Users\Dev User\App Fixture\notes — unicode test.txt").unwrap(),
            "/mnt/c/Users/Dev User/App Fixture/notes — unicode test.txt"
        );
        assert_eq!(
            win_to_wsl_path(r"\\?\D:\REA-Sandbox\Input\sample.exe").unwrap(),
            "/mnt/d/REA-Sandbox/Input/sample.exe"
        );
    }

    #[test]
    fn rejects_traversal_unc_and_relative_paths() {
        assert_eq!(
            win_to_wsl_path(r"D:\REA-Sandbox\..\secret.dll")
                .unwrap_err()
                .code,
            "ENGINE_PATH_TRAVERSAL_REJECTED"
        );
        assert_eq!(
            win_to_wsl_path(r"\\server\share\file.dll")
                .unwrap_err()
                .code,
            "ENGINE_PATH_UNC_REJECTED"
        );
        assert_eq!(
            win_to_wsl_path(r"relative\sample.dll").unwrap_err().code,
            "ENGINE_PATH_NOT_DRIVE_ABSOLUTE"
        );
    }

    #[test]
    fn validates_wsl_paths_and_distro_names() {
        assert_eq!(
            validate_wsl_posix_path("/opt/rea-controller/controller.py", "controller").unwrap(),
            "/opt/rea-controller/controller.py"
        );
        assert!(validate_wsl_posix_path("/opt/../etc/shadow", "controller").is_err());
        assert!(validate_wsl_distro_name("Ubuntu-24.04").is_ok());
        assert!(validate_wsl_distro_name("Ubuntu; rm -rf /").is_err());
    }
}
