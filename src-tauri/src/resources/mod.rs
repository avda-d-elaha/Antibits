use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMetricsSnapshot {
    pub os_label: String,
    pub cpu_usage_percent: f32,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_status_note: String,
    pub system_drive_free_gb: Option<f64>,
    pub system_drive_total_gb: Option<f64>,
}

pub struct ResourceMonitor {
    system: Mutex<System>,
}

impl Default for ResourceMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceMonitor {
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let mut sys = System::new_with_specifics(refresh);
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            system: Mutex::new(sys),
        }
    }

    pub fn sample(&self) -> SystemMetricsSnapshot {
        let (cpu_usage, ram_used_mb, ram_total_mb) = if let Ok(mut sys) = self.system.lock() {
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let cpu = sys.global_cpu_usage();
            let used = sys.used_memory() / (1024 * 1024);
            let total = sys.total_memory() / (1024 * 1024);
            (cpu, used, total)
        } else {
            (0.0, 0, 0)
        };

        let disks = Disks::new_with_refreshed_list();
        let primary_disk = disks
            .list()
            .iter()
            .find(|d| {
                let m = d.mount_point().to_string_lossy();
                m.eq_ignore_ascii_case("C:\\") || m == "/"
            })
            .or_else(|| disks.list().first());

        let (free_gb, total_gb) = match primary_disk {
            Some(d) => (
                Some((d.available_space() as f64) / 1_073_741_824.0),
                Some((d.total_space() as f64) / 1_073_741_824.0),
            ),
            None => (None, None),
        };

        let os_label = format!(
            "{} {}",
            System::name().unwrap_or_else(|| "Windows".to_string()),
            std::env::consts::ARCH
        );

        SystemMetricsSnapshot {
            os_label,
            cpu_usage_percent: (cpu_usage * 10.0).round() / 10.0,
            ram_used_mb,
            ram_total_mb,
            gpu_usage_percent: None,
            gpu_status_note: "Unavailable (not bound in Phase 1)".to_string(),
            system_drive_free_gb: free_gb.map(|v| (v * 10.0).round() / 10.0),
            system_drive_total_gb: total_gb.map(|v| (v * 10.0).round() / 10.0),
        }
    }
}
