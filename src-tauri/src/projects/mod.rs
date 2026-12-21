pub mod explorer;
pub mod manifest;
pub mod types;

#[cfg(test)]
mod tests {
    use super::explorer::{enumerate_directory_bounded, read_safe_text_preview};
    use super::manifest::{
        atomic_write_manifest, build_input_ref, read_and_migrate_manifest, sanitize_project_slug,
        verify_manifest_inputs,
    };
    use super::types::{
        InputSyncStatus, ProjectConfiguration, ProjectManifest, CURRENT_MANIFEST_SCHEMA_VERSION,
    };
    use chrono::Utc;
    use std::fs;
    use std::sync::atomic::AtomicBool;
    use tempfile::tempdir;
    use uuid::Uuid;

    #[test]
    fn sanitizes_reserved_windows_names_and_unicode() {
        assert_eq!(sanitize_project_slug("CON"), "con-project");
        assert_eq!(
            sanitize_project_slug("My Sample App 2026!"),
            "my-sample-app-2026"
        );
    }

    #[test]
    fn atomic_manifest_round_trip_and_change_and_missing_detection() {
        let dir = tempdir().unwrap();
        let target_file = dir.path().join("sample app — тест.dll");
        fs::write(&target_file, b"original-binary-payload-v1").unwrap();

        let input_ref = build_input_ref(&target_file.to_string_lossy()).unwrap();
        assert_eq!(input_ref.status, InputSyncStatus::Ok);
        assert!(input_ref.fingerprint_sha256.as_ref().unwrap().len() == 64);

        let manifest_path = dir.path().join("workspace.antibits");
        let mut manifest = ProjectManifest {
            schema_version: CURRENT_MANIFEST_SCHEMA_VERSION,
            project_id: Uuid::new_v4().to_string(),
            project_name: "Sample Workspace".into(),
            created_at: Utc::now(),
            last_opened_at: Utc::now(),
            inputs: vec![input_ref],
            configuration: ProjectConfiguration::default(),
            execution_history: vec![],
            artifacts: vec![],
            reports: vec![],
            checkpoints: vec![],
        };

        let mtime = atomic_write_manifest(&manifest_path, &manifest, None).unwrap();
        assert!(mtime.is_some());

        // Reopen cleanly
        let (mut loaded, migrated, loaded_mtime) =
            read_and_migrate_manifest(&manifest_path).unwrap();
        assert!(migrated.is_none());
        let (changed, missing) = verify_manifest_inputs(&mut loaded);
        assert_eq!((changed, missing), (0, 0));

        // Modify input on disk -> SHA-256 mismatch detected!
        fs::write(&target_file, b"modified-binary-payload-v2").unwrap();
        let (changed2, missing2) = verify_manifest_inputs(&mut loaded);
        assert_eq!((changed2, missing2), (1, 0));
        assert_eq!(loaded.inputs[0].status, InputSyncStatus::Changed);

        // Remove input on disk -> Missing detected!
        fs::remove_file(&target_file).unwrap();
        let (changed3, missing3) = verify_manifest_inputs(&mut loaded);
        assert_eq!((changed3, missing3), (0, 1));
        assert_eq!(loaded.inputs[0].status, InputSyncStatus::Missing);

        // Concurrent modification guard rejects stale mtime
        manifest.project_name = "Concurrent Edit".into();
        let err = atomic_write_manifest(
            &manifest_path,
            &manifest,
            Some(loaded_mtime.unwrap().wrapping_sub(5000)),
        )
        .unwrap_err();
        assert_eq!(err.code, "MANIFEST_CONCURRENT_MODIFICATION");
    }

    #[test]
    fn migrates_legacy_schema_v0_and_rejects_future_schema_and_credentials() {
        let dir = tempdir().unwrap();
        let legacy_path = dir.path().join("legacy.antibits");
        fs::write(
            &legacy_path,
            r#"{"schemaVersion":0,"projectId":"p1","projectName":"Legacy","createdAt":"2026-01-01T00:00:00Z","lastOpenedAt":"2026-01-01T00:00:00Z"}"#,
        )
        .unwrap();

        let (migrated_manifest, from_ver, _) = read_and_migrate_manifest(&legacy_path).unwrap();
        assert_eq!(from_ver, Some(0));
        assert_eq!(
            migrated_manifest.schema_version,
            CURRENT_MANIFEST_SCHEMA_VERSION
        );

        let future_path = dir.path().join("future.antibits");
        fs::write(&future_path, r#"{"schemaVersion":99,"projectId":"p2"}"#).unwrap();
        assert_eq!(
            read_and_migrate_manifest(&future_path).unwrap_err().code,
            "MANIFEST_UNSUPPORTED_VERSION"
        );

        let mut bad = migrated_manifest;
        bad.configuration.notes = "my token is Bearer eyJsecret123".into();
        assert_eq!(
            atomic_write_manifest(&dir.path().join("bad.antibits"), &bad, None)
                .unwrap_err()
                .code,
            "MANIFEST_CREDENTIALS_FORBIDDEN"
        );
    }

    #[test]
    fn enumerates_directories_with_bounds_and_rejects_binaries_in_text_preview() {
        let dir = tempdir().unwrap();
        fs::create_dir_all(dir.path().join("sub")).unwrap();
        let txt = dir.path().join("sub").join("notes.json");
        fs::write(&txt, "{\"ok\": true}\n").unwrap();
        let bin = dir.path().join("app.exe");
        fs::write(&bin, b"MZ\x00\x00binary\x00data").unwrap();

        let cancel = AtomicBool::new(false);
        let enum_res =
            enumerate_directory_bounded(&dir.path().to_string_lossy(), Some(3), Some(50), &cancel)
                .unwrap();
        assert!(!enum_res.cancelled);
        assert!(enum_res.entries.len() >= 3);

        // Pre-cancelled scan returns cleanly
        let cancelled_flag = AtomicBool::new(true);
        let cancel_res = enumerate_directory_bounded(
            &dir.path().to_string_lossy(),
            Some(3),
            Some(50),
            &cancelled_flag,
        )
        .unwrap();
        assert!(cancel_res.cancelled);

        // Text preview reads JSON cleanly and blocks binary EXE
        let preview = read_safe_text_preview(&txt.to_string_lossy()).unwrap();
        assert_eq!(preview.language_hint, "json");
        assert!(preview.read_only);
        assert_eq!(
            read_safe_text_preview(&bin.to_string_lossy())
                .unwrap_err()
                .code,
            "TEXT_PREVIEW_BINARY_FILE"
        );
    }
}
