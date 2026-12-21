pub mod adapters;
pub mod ai;
pub mod analysis;
pub mod cleanroom;
pub mod commands;
pub mod configuration;
pub mod database;
pub mod dependencies;
pub mod diagnostics;
pub mod discovery;
pub mod engine;
pub mod jobs;
pub mod logging;
pub mod projects;
pub mod resources;
pub mod security;

use commands::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    logging::init_tracing();

    // Strict Single-Instance Lock: never allow a second desktop instance to open simultaneously.
    let instance_guard = security::single_instance::SingleInstanceGuard::acquire();
    if instance_guard.is_secondary_instance() {
        instance_guard.focus_existing_window();
        return;
    }

    let app_state = AppState::initialize_with_guard(instance_guard)
        .expect("Failed to initialize Antibits backend state");

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_app_metadata,
            commands::get_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::get_workspace_layout,
            commands::save_workspace_layout,
            commands::inspect_import_path,
            commands::get_system_metrics,
            commands::get_engine_status,
            commands::get_diagnostic_logs,
            commands::open_github_repository,
            commands::discovery::get_onboarding_state,
            commands::discovery::complete_onboarding,
            commands::discovery::reset_onboarding,
            commands::discovery::get_cached_discovery,
            commands::discovery::run_system_detection,
            commands::discovery::run_tool_discovery,
            commands::discovery::cancel_discovery,
            commands::discovery::verify_tool,
            commands::discovery::locate_tool_installation,
            commands::discovery::clear_tool_override,
            commands::discovery::repair_tool_integration,
            commands::discovery::get_tool_diagnostic_report,
            commands::discovery::compute_setup_plan,
            commands::projects::list_recent_projects,
            commands::projects::remove_recent_project,
            commands::projects::create_project,
            commands::projects::open_project,
            commands::projects::save_project,
            commands::projects::save_project_as,
            commands::projects::rename_project,
            commands::projects::duplicate_project_config,
            commands::projects::export_project_metadata,
            commands::projects::add_project_input,
            commands::projects::remove_project_input,
            commands::projects::relocate_project_input,
            commands::projects::verify_project_inputs,
            commands::projects::cancel_directory_enumeration,
            commands::projects::enumerate_project_directory,
            commands::projects::read_safe_text_preview,
            commands::engine::get_cached_engine_state,
            commands::engine::check_engine_health,
            commands::engine::discover_engine_capabilities,
            commands::engine::list_operation_presets,
            commands::engine::save_operation_preset,
            commands::engine::delete_operation_preset,
            commands::engine::build_operation_plan,
            commands::engine::execute_readonly_operation,
            commands::engine::cancel_engine_operation,
            commands::engine::list_engine_runs,
            commands::engine::list_existing_rea_artifacts,
            commands::engine::read_rea_artifact,
            commands::engine::export_rea_artifact,
            commands::jobs::submit_pipeline_job,
            commands::jobs::approve_and_start_job,
            commands::jobs::stop_pipeline_job,
            commands::jobs::retry_pipeline_job,
            commands::jobs::resume_job_from_checkpoint,
            commands::jobs::list_pipeline_jobs,
            commands::jobs::get_pipeline_job,
            commands::jobs::get_job_logs,
            commands::jobs::list_job_checkpoints,
            commands::jobs::prepare_close_with_active_jobs,
            commands::ai::detect_ai_runtime,
            commands::ai::start_local_ollama,
            commands::ai::get_ai_model_details,
            commands::ai::list_ai_conversations,
            commands::ai::create_ai_conversation,
            commands::ai::get_ai_conversation,
            commands::ai::delete_ai_conversation,
            commands::ai::send_ai_message,
            commands::ai::stop_ai_generation,
            commands::ai::resolve_ai_action_proposal,
            commands::dependencies::get_trusted_package_catalog,
            commands::dependencies::preview_dependency_plan,
            commands::dependencies::execute_dependency_plan,
            commands::dependencies::cancel_dependency_run,
            commands::dependencies::run_tool_repair_workflow,
            commands::dependencies::fix_tool_one_click,
            commands::dependencies::fix_all_tool_issues,
            commands::dependencies::list_dependency_runs,
            commands::dependencies::get_dependency_run,
            commands::analysis::analyze_binary_math,
            commands::analysis::compare_binaries_math,
            commands::analysis::read_binary_hex_page,
            commands::analysis::extract_binary_strings,
            commands::hardening::get_core_security_status,
            commands::hardening::verify_audit_chain,
            commands::hardening::run_retention_cleanup,
            commands::hardening::export_support_diagnostics,
            commands::cleanroom::scan_installed_apps_registry,
            commands::cleanroom::list_registry_snapshots,
            commands::cleanroom::diff_registry_footprint_snapshots,
            commands::cleanroom::prepare_sandbox_trace_session,
            commands::cleanroom::launch_sandbox_trace_session,
            commands::cleanroom::parse_sandbox_trace_output,
            commands::cleanroom::list_sandbox_trace_sessions,
            commands::cleanroom::diff_sandbox_trace_sessions,
            commands::cleanroom::generate_cleanroom_spec_and_scaffold,
            commands::cleanroom::build_and_verify_cleanroom_workspace,
            commands::cleanroom::list_cleanroom_workspaces,
        ])
        .run(tauri::generate_context!())
        .expect("Error while running Antibits Tauri application");
}
