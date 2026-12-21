# Antibits — Application Architecture (Phase 1 Foundation)

## Layered Communication Architecture

```text
Desktop Frontend (React 18 + TypeScript Strict + Zustand + Tailwind)
        │
        ▼  Typed Tauri 2 IPC (src/services/ipc.ts -> src-tauri/src/commands/)
Native Application Backend (Rust + Tokio + Serde + SQLite)
        │
        ▼  Controlled Engine Adapter (Phase 1: OfflineStubAdapter; Phase 4: WSL2 Bridge)
Existing REA Autopilot Engine (External, Independent, Unmodified)
```

## Security & Isolation Invariants

1. **No Arbitrary Shell Execution:** The frontend cannot spawn processes, execute shell commands, or access arbitrary filesystem paths.
2. **Validated IPC & Paths:** Every Tauri command validates inputs in Rust (`src-tauri/src/security/`) before touching local metadata or inspecting paths.
3. **Non-Executing Imports:** Inspecting or importing a file (`EXE`, `DLL`, folder, `.antibits`) strictly reads metadata only — it never executes the target binary or modifies source files.
4. **Strict Tauri Capabilities & CSP:** `src-tauri/capabilities/default.json` restricts native capabilities to window controls and dialog file/folder selection. `tauri.conf.json` enforces a strict Content Security Policy.
5. **Local-First Persistence:** Settings and workspace state persist atomically in a versioned local SQLite database (`migrations/0001_initial_foundation.sql`) under the user's standard AppData directory.
6. **Honest Phase 1 Boundaries:** Live REA engine execution, live tool installation, and live Ollama inference are intentionally disabled in Phase 1. Any UI preview data is strictly gated behind a clearly labelled `[DEV FIXTURE]` toggle and never misrepresented as live telemetry.
