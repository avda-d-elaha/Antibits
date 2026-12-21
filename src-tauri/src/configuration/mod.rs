use crate::diagnostics::AppErrorPayload;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeneralSettings {
    pub startup_behavior: String,
    pub max_recent_projects: u32,
    pub default_workspace_dir: String,
    pub language: String,
    pub check_updates: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettings {
    pub theme: String,
    pub accent_color: String,
    pub font_size: u32,
    pub editor_font: String,
    pub editor_font_size: u32,
    pub interface_scale: u32,
    pub reduced_motion: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EngineSettings {
    pub engine_mode: String,
    pub wsl_distro: String,
    pub rea_engine_path: String,
    pub rea_controller_path: String,
    pub auto_reconnect: bool,
    pub request_timeout_secs: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiSettings {
    pub runtime_provider: String,
    pub local_endpoint: String,
    pub preferred_model: String,
    pub include_project_context: bool,
    pub max_context_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ToolsSettings {
    pub discovery_paths: Vec<String>,
    pub verify_on_startup: bool,
    pub auto_install_optional: bool,
    pub prefer_existing_installations: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettings {
    pub projects_root: String,
    pub artifacts_root: String,
    pub temp_root: String,
    pub retention_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceSettings {
    pub max_concurrent_jobs: u32,
    pub cpu_limit_percent: u32,
    pub memory_limit_mb: u32,
    pub enable_resource_monitoring: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrivacySecuritySettings {
    pub local_only_operation: bool,
    pub require_execution_approval: bool,
    pub redact_sensitive_logs: bool,
    pub telemetry_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub schema_version: u32,
    pub general: GeneralSettings,
    pub appearance: AppearanceSettings,
    pub engine: EngineSettings,
    pub ai: AiSettings,
    pub tools: ToolsSettings,
    pub workspace: WorkspaceSettings,
    pub performance: PerformanceSettings,
    pub privacy_security: PrivacySecuritySettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            general: GeneralSettings {
                startup_behavior: "welcome".to_string(),
                max_recent_projects: 10,
                default_workspace_dir: String::new(),
                language: "en-US".to_string(),
                check_updates: false,
            },
            appearance: AppearanceSettings {
                theme: "oled-dark".to_string(),
                accent_color: "#8B5CF6".to_string(),
                font_size: 13,
                editor_font: "JetBrains Mono".to_string(),
                editor_font_size: 13,
                interface_scale: 100,
                reduced_motion: false,
            },
            engine: EngineSettings {
                engine_mode: "wsl2-bridge".to_string(),
                wsl_distro: "Ubuntu".to_string(),
                rea_engine_path: String::new(),
                rea_controller_path: "/opt/rea-controller/controller.py".to_string(),
                auto_reconnect: false,
                request_timeout_secs: 30,
            },
            ai: AiSettings {
                runtime_provider: "ollama-local".to_string(),
                local_endpoint: "http://127.0.0.1:11434".to_string(),
                preferred_model: String::new(),
                include_project_context: true,
                max_context_tokens: 16384,
            },
            tools: ToolsSettings {
                discovery_paths: Vec::new(),
                verify_on_startup: false,
                auto_install_optional: false,
                prefer_existing_installations: true,
            },
            workspace: WorkspaceSettings {
                projects_root: String::new(),
                artifacts_root: String::new(),
                temp_root: String::new(),
                retention_days: 30,
            },
            performance: PerformanceSettings {
                max_concurrent_jobs: 2,
                cpu_limit_percent: 80,
                memory_limit_mb: 4096,
                enable_resource_monitoring: true,
            },
            privacy_security: PrivacySecuritySettings {
                local_only_operation: true,
                require_execution_approval: true,
                redact_sensitive_logs: true,
                telemetry_enabled: false,
            },
        }
    }
}

impl AppSettings {
    pub fn validate(&self) -> Result<(), AppErrorPayload> {
        if !is_valid_hex_color(&self.appearance.accent_color) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_ACCENT",
                "Accent color must be a valid 6-digit hex color (e.g., #8B5CF6).",
                format!("Invalid accentColor: {}", self.appearance.accent_color),
                "Select a preset accent or enter a #RRGGBB hex value.",
                false,
            ));
        }

        if !(11..=18).contains(&self.appearance.font_size) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_FONT_SIZE",
                "Application font size must be between 11px and 18px.",
                format!("Out-of-range fontSize: {}", self.appearance.font_size),
                "Choose a font size between 11 and 18.",
                false,
            ));
        }

        if !(11..=20).contains(&self.appearance.editor_font_size) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_EDITOR_FONT_SIZE",
                "Editor font size must be between 11px and 20px.",
                format!(
                    "Out-of-range editorFontSize: {}",
                    self.appearance.editor_font_size
                ),
                "Choose an editor font size between 11 and 20.",
                false,
            ));
        }

        if !matches!(self.appearance.interface_scale, 100 | 125 | 150 | 175 | 200) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_SCALE",
                "Interface scale must be 100%, 125%, 150%, 175%, or 200%.",
                format!(
                    "Unsupported interfaceScale: {}",
                    self.appearance.interface_scale
                ),
                "Select one of the supported Windows scaling presets.",
                false,
            ));
        }

        if !(1..=8).contains(&self.performance.max_concurrent_jobs) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_CONCURRENCY",
                "Concurrent jobs must be between 1 and 8.",
                format!(
                    "Out-of-range maxConcurrentJobs: {}",
                    self.performance.max_concurrent_jobs
                ),
                "Choose a value between 1 and 8.",
                false,
            ));
        }

        if !(10..=100).contains(&self.performance.cpu_limit_percent) {
            return Err(AppErrorPayload::new(
                "SETTINGS_INVALID_CPU_LIMIT",
                "CPU limit percentage must be between 10% and 100%.",
                format!(
                    "Out-of-range cpuLimitPercent: {}",
                    self.performance.cpu_limit_percent
                ),
                "Choose a percentage between 10 and 100.",
                false,
            ));
        }

        if !self.ai.local_endpoint.is_empty()
            && !(self.ai.local_endpoint.starts_with("http://127.0.0.1")
                || self.ai.local_endpoint.starts_with("http://localhost"))
            && self.privacy_security.local_only_operation
        {
            return Err(AppErrorPayload::new(
                "SETTINGS_LOCAL_ONLY_VIOLATION",
                "Local-only mode restricts the AI runtime endpoint to localhost (127.0.0.1).",
                format!("Rejected non-local AI endpoint: {}", self.ai.local_endpoint),
                "Use http://127.0.0.1:11434 or explicitly disable Local-Only Operation in Privacy & Security.",
                false,
            ));
        }

        Ok(())
    }
}

fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_valid() {
        assert!(AppSettings::default().validate().is_ok());
    }

    #[test]
    fn rejects_invalid_accent_and_remote_endpoint_in_local_mode() {
        let mut s = AppSettings::default();
        s.appearance.accent_color = "violet".to_string();
        assert_eq!(s.validate().unwrap_err().code, "SETTINGS_INVALID_ACCENT");

        let mut s2 = AppSettings::default();
        s2.ai.local_endpoint = "https://example.com/api".to_string();
        assert_eq!(
            s2.validate().unwrap_err().code,
            "SETTINGS_LOCAL_ONLY_VIOLATION"
        );
    }
}
