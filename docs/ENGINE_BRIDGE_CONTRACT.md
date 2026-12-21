# Antibits — Phase 4 Engine Bridge Contract (`1.3.0`)

## 1. Architectural Separation

Antibits communicates with the existing **REA Autopilot** engine exclusively through a typed, fixed-argv Rust backend bridge (`src-tauri/src/engine/wsl_bridge.rs`).

```text
Desktop Frontend (React / TypeScript)
        ↓  Typed Tauri IPC v2 (contracts/ipc-contract.v1.json)
Native Rust Backend (Validation, Dedup Guard, Cancellation, SQLite)
        ↓  Fixed-Argv WSL2 CLI Bridge (CREATE_NO_WINDOW, zero shell interpolation)
Existing Unmodified REA Autopilot (WSL2 Ubuntu)
  • /opt/rea-controller/controller.py (read-only)
  • <wsl-home>/rea-test/autopilot/engine/rea_autopilot.py (V2 CLI)
```

- **Zero modification** is made to `/opt/rea-controller/`, `/home/<user>/rea-test/`, or any user-configured Sandbox directories.
- **Zero shell interpreters** (`bash -c`, `sh -c`, `cmd /C`) are invoked with user-supplied paths — all WSL calls use `wsl.exe -d <distro> --exec python3 ...`, which invokes `execvp` directly inside WSL2 without spawning `/bin/bash`, preserving Windows backslashes verbatim and preventing shell expansion.
- **Zero privilege escalation**: Antibits never invokes `sudo` or attempts to bypass the `rea-controller` service account ACL on `/var/lib/rea-controller/jobs/autopilot.db`. That boundary is surfaced honestly in the Health & Diagnostics UI.
- **Zero automatic binary execution**: Imported `.exe`/`.dll` inputs are strictly parsed statically (read-only) and never executed on the host.

## 2. Verified Read-Only Operations Enabled in Phase 4

| Operation ID | Category | Fixed-Argv REA Subcommand | Target Required |
|---|---|---|---|
| `rea_controller_validate_path` | File Information | `controller.py validate-path --path <win_path>` | Yes (`.exe`/`.dll`) |
| `rea_classify` | File Information | `rea_autopilot.py classify --target <wsl_path>` | Yes (`.exe`/`.dll`) |
| `rea_discover` | Project Discovery | `rea_autopilot.py discover --target <wsl_path>` | Yes (file or dir) |
| `rea_inventory` | Dependency Inspection | `rea_autopilot.py inventory --target <wsl_path>` | Yes (file or dir) |
| `rea_adapters_status` | Report Generation | `rea_autopilot.py adapters-status` | No |
| `rea_toolchains` | Build Verification | `rea_autopilot.py toolchains` | No |

### Gated Operations Honestly Deferred to Phase 5

The following engine workflows are reported in the capability catalog as `gated_phase5` (`supportedInPhase4: false`, `availableNow: false`) and rejected by the backend allowlist if requested in Phase 4:

- `rea_analyze_gated` (`rea_autopilot.py analyze`) — Batched headless Ghidra static analysis
- `rea_record_feature` (`rea_autopilot.py record-feature / prepare-sandbox`) — Disposable Windows Sandbox tracing
- `rea_plan_architecture` (`rea_autopilot.py plan`) — Specification & architecture planning
- `rea_build_verify` (`rea_autopilot.py build-cmake / verify-bindings`) — Clean-room compilation & provenance verification

## 3. Reliability, Concurrency & Offline Guarantees

- **Correlation IDs:** Every health check and run generates a unique `AB-ENG-XXXXXXXX` correlation identifier recorded in structured logs and SQLite.
- **Duplicate Submission Prevention:** An in-memory RAII lock (`active_engine_runs`) computes a deterministic dedup key (`project_id|target_path|sorted_operations`) and rejects concurrent identical runs with `ENGINE_DUPLICATE_SUBMISSION`.
- **Timeouts & Cancellation:** Every WSL subprocess obeys `settings.engine.request_timeout_secs` (clamped `5–300s`), bounded 512 KB stdout/stderr pipes, and cooperative `AtomicBool` cancellation (`cancel_engine_operation`).
- **Ordered Events:** Execution emits sequence-numbered, deduplicated `engine://run-event` events (`seq`, `eventId`, `runId`, `correlationId`, `status`, `message`).
- **Offline Mode:** When WSL/REA is offline or `engineMode = "offline-only"` is configured, Antibits remains fully usable for opening `.antibits` projects, inspecting cached engine state, viewing Windows sandbox and SQLite-persisted run reports, and changing settings.
- **Untrusted Artifact Policy:** Existing REA artifacts from user-configured Sandbox folders and WSL `<autopilot_root>/{jobs,artifacts,release_candidates,phase_c/artifacts}` are strictly allowlist-checked, capped at 256 KB read-only preview, and rendered as untrusted plain text / JSON.
