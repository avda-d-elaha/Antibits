pub mod runner;
pub mod types;

pub use runner::{
    describe_stage_operation, inspect_rea_workspace_checkpoints, job_to_engine_run_record,
    parse_rea_workspace_checkpoint, run_single_stage, validate_pipeline_operation_ids,
    ActiveJobControl, JobRuntimeController,
};
pub use types::{
    compute_job_controls, ActiveJobCloseAction, CheckpointsBundle, JobCheckpointRecord,
    JobControlsAvailability, JobLogEntry, JobLogsPage, JobStageState, PipelineJobRecord,
    PipelineStageRecord, PrepareCloseResult, RawReaJobState, ReaWorkspaceCheckpoint,
    ReaWorkspaceStageInfo, SubmitPipelineJobRequest,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn controls_never_simulate_pause_and_gate_checkpoint_resume_honestly() {
        let running_ctrl = compute_job_controls(&JobStageState::Running, &[], false);
        assert!(!running_ctrl.can_pause);
        assert!(running_ctrl.pause_unavailable_reason.is_some());
        assert!(running_ctrl.can_stop);
        assert!(!running_ctrl.can_resume_checkpoint);

        let cp = JobCheckpointRecord {
            checkpoint_id: "CP-001".to_string(),
            job_id: "JOB-001".to_string(),
            label: "After stage 1".to_string(),
            stage_index: 1,
            completed_operation_ids: vec!["rea_controller_validate_path".into()],
            remaining_operation_ids: vec!["rea_classify".into()],
            target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
            target_sha256: None,
            resumable: true,
            notes: "Stage 1 verified".into(),
            created_at: Utc::now(),
        };

        let interrupted_ctrl = compute_job_controls(
            &JobStageState::Interrupted,
            std::slice::from_ref(&cp),
            false,
        );
        assert!(!interrupted_ctrl.can_pause);
        assert!(interrupted_ctrl.can_resume_checkpoint);
        assert_eq!(
            interrupted_ctrl.resume_checkpoint_id.as_deref(),
            Some("CP-001")
        );
        assert!(interrupted_ctrl.can_retry);

        let completed_ctrl = compute_job_controls(&JobStageState::Completed, &[cp], true);
        assert!(!completed_ctrl.can_resume_checkpoint);
        assert!(completed_ctrl.can_open_results);
    }

    #[test]
    fn parses_real_rea_job_state_json_schema() {
        let raw_json = r#"{
          "job_id": "job_textstats_01",
          "created_utc": "2026-12-15T00:26:29.025388+00:00",
          "stages": {
            "discover": {
              "status": "completed",
              "updated_utc": "2026-12-15T00:26:29.025395+00:00",
              "detail": { "overall_app_type": "cli_exe", "file_count": 1 }
            },
            "correlate_vowels": {
              "status": "completed",
              "updated_utc": "2026-12-15T00:32:55.960293+00:00",
              "detail": { "confidence": "MEDIUM" }
            }
          },
          "updated_utc": "2026-12-15T00:32:55.960293+00:00"
        }"#;
        let parsed: RawReaJobState = serde_json::from_str(raw_json).unwrap();
        let cp = parse_rea_workspace_checkpoint(
            "/home/user/rea-test/autopilot/jobs/job_textstats_01".into(),
            true,
            parsed,
        );
        assert_eq!(cp.job_id, "job_textstats_01");
        assert_eq!(cp.stages.len(), 2);
        assert!(cp.verified_via_cli);
    }

    #[test]
    fn validates_allowlisted_and_rejects_gated_pipeline_ops() {
        assert!(validate_pipeline_operation_ids(&[
            "rea_controller_validate_path".into(),
            "rea_classify".into()
        ])
        .is_ok());
        assert_eq!(
            validate_pipeline_operation_ids(&["rea_analyze_gated".into()])
                .unwrap_err()
                .code,
            "JOB_OPERATION_UNAVAILABLE"
        );
        assert_eq!(
            validate_pipeline_operation_ids(&[]).unwrap_err().code,
            "JOB_NO_OPERATIONS"
        );
    }
}
