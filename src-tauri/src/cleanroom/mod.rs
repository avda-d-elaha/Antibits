pub mod registry_scan;
pub mod sandbox_trace;
pub mod spec_builder;
pub mod types;

pub use registry_scan::{capture_installed_apps_snapshot, diff_registry_snapshots};
pub use sandbox_trace::{
    diff_trace_summaries, launch_approved_sandbox_wsb, parse_trace_artifact,
    prepare_isolated_sandbox_session,
};
pub use spec_builder::{
    build_and_verify_cleanroom, scaffold_cleanroom_workspace, synthesize_cleanroom_spec,
};
pub use types::{
    AppPathEntry, CleanRoomBuildResult, CleanRoomSpec, CleanRoomWorkspaceRecord,
    DifferentialTraceReport, GoldenTestCase, InstalledAppEntry, ModifiedAppDiff,
    RegistryFootprintDiff, RegistryFootprintSnapshot, RegistryFootprintSummary,
    SandboxTraceSession, SandboxTraceSummary,
};
