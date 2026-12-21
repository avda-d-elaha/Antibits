use crate::database::Database;
use crate::diagnostics::AppErrorPayload;
use crate::security::dpapi::{dpapi_protect, dpapi_unprotect};
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditChainEntry {
    pub seq: i64,
    pub event_id: String,
    pub category: String,
    pub action: String,
    pub payload_json: String,
    pub prev_hash: String,
    pub entry_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditChainVerification {
    pub valid: bool,
    pub total_entries: usize,
    pub head_hash: String,
    pub broken_at_seq: Option<i64>,
    pub detail: String,
    pub verified_at: DateTime<Utc>,
}

fn compute_entry_hash(
    prev_hash: &str,
    event_id: &str,
    category: &str,
    action: &str,
    payload_json: &str,
    created_at_rfc3339: &str,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(prev_hash.as_bytes());
    hasher.update(b"|");
    hasher.update(event_id.as_bytes());
    hasher.update(b"|");
    hasher.update(category.as_bytes());
    hasher.update(b"|");
    hasher.update(action.as_bytes());
    hasher.update(b"|");
    hasher.update(payload_json.as_bytes());
    hasher.update(b"|");
    hasher.update(created_at_rfc3339.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

impl Database {
    /// Appends a tamper-evident SHA-256 hash-chained audit record to SQLite.
    pub fn append_audit_chain_event(
        &self,
        category: &str,
        action: &str,
        payload: &serde_json::Value,
    ) -> Result<String, AppErrorPayload> {
        let mut guard = self.lock_conn("append_audit_chain_event")?;
        let tx = guard.transaction().map_err(|e| {
            AppErrorPayload::new(
                "AUDIT_TX_FAILED",
                "Failed to begin audit chain transaction.",
                e.to_string(),
                "Check local SQLite health.",
                true,
            )
        })?;

        let prev_hash: String = tx
            .query_row(
                "SELECT entry_hash FROM audit_hash_chain ORDER BY seq DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| {
                AppErrorPayload::new(
                    "AUDIT_PREV_READ_FAILED",
                    "Failed reading audit chain head.",
                    e.to_string(),
                    "Verify database integrity.",
                    true,
                )
            })?
            .unwrap_or_else(|| GENESIS_HASH.to_string());

        let event_id = format!("AUD-{}", Uuid::new_v4().to_string()[..10].to_uppercase());
        let created_at = Utc::now().to_rfc3339();
        let payload_json = serde_json::to_string(payload).unwrap_or_else(|_| "{}".into());
        let entry_hash = compute_entry_hash(
            &prev_hash,
            &event_id,
            category,
            action,
            &payload_json,
            &created_at,
        );

        tx.execute(
            "INSERT INTO audit_hash_chain (event_id, category, action, payload_json, prev_hash, entry_hash, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                event_id,
                category,
                action,
                payload_json,
                prev_hash,
                entry_hash,
                created_at
            ],
        )
        .map_err(|e| {
            AppErrorPayload::new(
                "AUDIT_INSERT_FAILED",
                "Failed writing tamper-evident audit entry.",
                e.to_string(),
                "Check disk space and SQLite permissions.",
                true,
            )
        })?;

        tx.commit().map_err(|e| {
            AppErrorPayload::new(
                "AUDIT_COMMIT_FAILED",
                "Failed committing audit hash chain entry.",
                e.to_string(),
                "Retry the operation.",
                true,
            )
        })?;

        Ok(entry_hash)
    }

    /// Recomputes every SHA-256 link from genesis to head and mathematically verifies
    /// that zero rows were modified, deleted, or reordered.
    pub fn verify_audit_chain(&self) -> Result<AuditChainVerification, AppErrorPayload> {
        let guard = self.lock_conn("verify_audit_chain")?;
        let mut stmt = guard
            .prepare(
                "SELECT seq, event_id, category, action, payload_json, prev_hash, entry_hash, created_at
                 FROM audit_hash_chain
                 ORDER BY seq ASC",
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "AUDIT_VERIFY_PREP_FAILED",
                    "Failed preparing audit chain verification query.",
                    e.to_string(),
                    "Inspect local SQLite database.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })
            .map_err(|e| {
                AppErrorPayload::new(
                    "AUDIT_VERIFY_QUERY_FAILED",
                    "Failed reading audit chain entries.",
                    e.to_string(),
                    "Inspect local SQLite database.",
                    true,
                )
            })?;

        let mut expected_prev = GENESIS_HASH.to_string();
        let mut total = 0usize;
        let mut broken_at = None;
        let mut broken_detail = None;

        for row in rows.flatten() {
            total += 1;
            let (seq, event_id, category, action, payload_json, prev_hash, entry_hash, created_at) =
                row;
            let expected_hash = compute_entry_hash(
                &expected_prev,
                &event_id,
                &category,
                &action,
                &payload_json,
                &created_at,
            );
            if prev_hash != expected_prev || entry_hash != expected_hash {
                broken_at = Some(seq);
                broken_detail = Some(format!(
                    "Integrity mismatch at sequence #{seq} ({event_id}): chain link or payload digest modified."
                ));
                break;
            }
            expected_prev = entry_hash;
        }

        let valid = broken_at.is_none();
        let detail = if let Some(msg) = broken_detail {
            msg
        } else if total == 0 {
            "Audit hash chain initialized (0 entries recorded yet).".to_string()
        } else {
            format!("All {total} audit chain entries mathematically verified from genesis to head.")
        };

        Ok(AuditChainVerification {
            valid,
            total_entries: total,
            head_hash: expected_prev,
            broken_at_seq: broken_at,
            detail,
            verified_at: Utc::now(),
        })
    }

    pub fn store_protected_secret(
        &self,
        key: &str,
        plaintext: &[u8],
        description: Option<&str>,
    ) -> Result<(), AppErrorPayload> {
        let blob = dpapi_protect(plaintext)?;
        let guard = self.lock_conn("store_protected_secret")?;
        guard
            .execute(
                "INSERT INTO protected_secrets (secret_key, dpapi_blob, description, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(secret_key) DO UPDATE SET
                   dpapi_blob = excluded.dpapi_blob,
                   description = excluded.description,
                   updated_at = excluded.updated_at",
                params![key, blob, description, Utc::now().to_rfc3339()],
            )
            .map_err(|e| {
                AppErrorPayload::new(
                    "VAULT_STORE_FAILED",
                    "Failed storing DPAPI-protected secret in SQLite.",
                    e.to_string(),
                    "Verify local database permissions.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn load_protected_secret(&self, key: &str) -> Result<Option<Vec<u8>>, AppErrorPayload> {
        let blob: Option<Vec<u8>> = {
            let guard = self.lock_conn("load_protected_secret")?;
            guard
                .query_row(
                    "SELECT dpapi_blob FROM protected_secrets WHERE secret_key = ?1",
                    params![key],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| {
                    AppErrorPayload::new(
                        "VAULT_LOAD_FAILED",
                        "Failed loading protected secret from SQLite.",
                        e.to_string(),
                        "Check local database health.",
                        true,
                    )
                })?
        };
        match blob {
            Some(b) => Ok(Some(dpapi_unprotect(&b)?)),
            None => Ok(None),
        }
    }

    /// Runs `PRAGMA quick_check` on the SQLite database to detect storage corruption early.
    pub fn check_integrity(&self) -> Result<(bool, String), AppErrorPayload> {
        let guard = self.lock_conn("check_integrity")?;
        let res: String = guard
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .map_err(|e| {
                AppErrorPayload::new(
                    "DB_INTEGRITY_CHECK_FAILED",
                    "SQLite integrity check could not complete.",
                    e.to_string(),
                    "Export a backup and inspect SQLite storage.",
                    true,
                )
            })?;
        Ok((res.eq_ignore_ascii_case("ok"), res))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn audit_hash_chain_verifies_intact_and_detects_single_row_tampering() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("audit_chain.db")).unwrap();

        db.append_audit_chain_event("runtime", "boot", &serde_json::json!({"phase": 8}))
            .unwrap();
        db.append_audit_chain_event("jobs", "approve", &serde_json::json!({"job": "JOB-1"}))
            .unwrap();
        db.append_audit_chain_event("security", "verify", &serde_json::json!({"ok": true}))
            .unwrap();

        let ok = db.verify_audit_chain().unwrap();
        assert!(ok.valid);
        assert_eq!(ok.total_entries, 3);
        assert!(ok.broken_at_seq.is_none());

        // Directly tamper row #2 payload inside SQLite -> chain verification MUST catch seq 2
        {
            let guard = db.lock_conn("tamper_test").unwrap();
            guard
                .execute(
                    "UPDATE audit_hash_chain SET payload_json = '{\"job\":\"TAMPERED\"}' WHERE seq = 2",
                    [],
                )
                .unwrap();
        }
        let tampered = db.verify_audit_chain().unwrap();
        assert!(!tampered.valid);
        assert_eq!(tampered.broken_at_seq, Some(2));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_vault_persists_encrypted_blob_and_recovers_secret() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("vault.db")).unwrap();
        db.store_protected_secret("test_key", b"s3cr3t-value", Some("QA test"))
            .unwrap();
        let loaded = db.load_protected_secret("test_key").unwrap().unwrap();
        assert_eq!(loaded, b"s3cr3t-value");

        let (healthy, msg) = db.check_integrity().unwrap();
        assert!(healthy, "PRAGMA quick_check failed: {msg}");
    }
}
