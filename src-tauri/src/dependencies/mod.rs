pub mod acquisition;
pub mod autofix;
pub mod catalog;
pub mod types;

pub use acquisition::{
    build_dependency_plan, execute_dependency_run, probe_trusted_source_metadata,
    run_repair_workflow,
};
pub use autofix::{build_one_click_fix_result, execute_tool_remediation};
pub use catalog::{lookup_trusted_spec, trusted_package_catalog};
pub use types::{
    BatchFixResult, DependencyActionType, DependencyItemStatus, DependencyPlanItem,
    DependencyPlanPreview, DependencyProgressEvent, DependencyRunItem, DependencyRunRecord,
    DependencyRunStatus, FixPermissionRequest, IntegrityVerificationStatus, OneClickFixResult,
    RepairCheckStep, RepairWorkflowResult, TrustedPackageSpec, TrustedSourceMetadata,
    TrustedSourceProvider,
};
