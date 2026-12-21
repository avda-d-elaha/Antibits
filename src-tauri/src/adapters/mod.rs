use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterContractSpec {
    pub id: String,
    pub display_name: String,
    pub target_environment: String,
    pub transport: String,
    pub phase_target: u8,
    pub active_in_phase1: bool,
}

pub fn planned_adapter_specs() -> Vec<AdapterContractSpec> {
    vec![
        AdapterContractSpec {
            id: "rea-controller-ro".to_string(),
            display_name: "REA Controller (Read-Only)".to_string(),
            target_environment: "WSL2 Ubuntu".to_string(),
            transport: "Fixed-Argv WSL2 CLI Bridge".to_string(),
            phase_target: 4,
            active_in_phase1: true,
        },
        AdapterContractSpec {
            id: "rea-autopilot-v2".to_string(),
            display_name: "REA Autopilot Engine V2 (Read-Only)".to_string(),
            target_environment: "WSL2 Ubuntu".to_string(),
            transport: "Fixed-Argv WSL2 CLI Bridge".to_string(),
            phase_target: 4,
            active_in_phase1: true,
        },
        AdapterContractSpec {
            id: "ollama-local".to_string(),
            display_name: "Local Ollama AI Runtime".to_string(),
            target_environment: "Windows Host (127.0.0.1:11434)".to_string(),
            transport: "Local Loopback HTTP".to_string(),
            phase_target: 6,
            active_in_phase1: true,
        },
        AdapterContractSpec {
            id: "trusted-package-manager".to_string(),
            display_name: "Trusted Package Acquisition (winget / WSL APT)".to_string(),
            target_environment: "Windows Host & WSL2 Ubuntu".to_string(),
            transport: "Allowlisted Fixed-Argv Package Bridge".to_string(),
            phase_target: 7,
            active_in_phase1: true,
        },
    ]
}
