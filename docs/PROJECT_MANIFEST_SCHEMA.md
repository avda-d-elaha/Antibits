# Antibits Project Manifest Format (`.antibits`, Schema v1)

## Design Principles

1. **Separated Metadata:** `.antibits` files live in Antibits' project workspace directory (default `%LOCALAPPDATA%\Antibits\Antibits\projects\`, or user-selected location), completely separated from imported application binaries and directories.
2. **Original Input Preservation:** Importing or removing inputs never renames, moves, executes, or modifies original files on disk.
3. **Atomic Persistence:** Manifests are written to a sibling temporary file (`.antibits.tmp.<uuid>`), synced to storage (`sync_all`), and atomically replaced over the target file. Concurrent external edits are detected via an expected modification timestamp guard (`expected_disk_mtime_ms`).
4. **Input Integrity & Change Detection:** Every imported file records a real SHA-256 fingerprint (`fingerprintSha256`) and byte length. On project reopen or manual verification, Antibits classifies each input as `ok`, `changed`, or `missing`.
5. **Credential Hygiene:** Manifest writes reject or redact credential-like fields; secrets are never stored in `.antibits` files.
6. **Versioned Schema Migrations:** `schemaVersion: 1` is validated on open; legacy schema `0` manifests are automatically migrated to v1, and unsupported future versions fail cleanly with a structured error.
