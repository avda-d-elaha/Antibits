pub mod path_bridge;
pub mod types;
pub mod wsl_bridge;

pub use types::{
    CachedEngineStateBundle, CapabilityExecutionMode, EngineCapabilityDescriptor,
    EngineConnectionState, EngineHealthReport, EngineRunEvent, EngineRunRecord,
    EngineStatusSnapshot, EngineStepResult, EngineStepStatus, ExecuteReadOnlyRequest,
    OperationPlan, OperationPlanRequest, OperationPreset, OperationSelectionMode,
    PlannedOperationStep, ReaAdapterHealth, ReaArtifactContent, ReaArtifactListResponse,
    ReaArtifactSource, ReaArtifactSummary, ReaControllerStatus, ReaToolchainsSnapshot,
    RejectedOperationItem, ENGINE_BRIDGE_PROTOCOL_VERSION,
};
pub use wsl_bridge::WslReaEngineBridge;

pub trait EngineBridge: Send + Sync {
    fn status(&self) -> EngineStatusSnapshot;
    fn set_status(&self, status: EngineStatusSnapshot);
}

impl EngineBridge for WslReaEngineBridge {
    fn status(&self) -> EngineStatusSnapshot {
        self.current_status()
    }

    fn set_status(&self, status: EngineStatusSnapshot) {
        self.update_status(status);
    }
}

/// Pure offline adapter retained for isolated unit tests.
pub struct OfflinePhase1EngineAdapter;

impl EngineBridge for OfflinePhase1EngineAdapter {
    fn status(&self) -> EngineStatusSnapshot {
        EngineStatusSnapshot {
            state: EngineConnectionState::OfflinePhase1,
            engine_name: "REA Autopilot (External Engine)".to_string(),
            engine_version: None,
            bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
            live_execution_enabled: false,
            offline_mode_available: true,
            summary: "Offline test adapter active.".to_string(),
        }
    }

    fn set_status(&self, _status: EngineStatusSnapshot) {}
}
