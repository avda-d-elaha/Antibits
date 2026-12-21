# Antibits v0.1.0 — Release Notes

**Release Date:** December 2026  
**Platform:** Windows 11 x64 (`x86_64-pc-windows-msvc`)  
**IPC Contract:** `v1.9.0` (100 validated typed commands · 6 event streams)  
**Database Schema:** SQLite `v9` (automatic pre-migration backups + `PRAGMA quick_check`)

---

## Highlights in v0.1.0

### 1. Native Desktop IDE Shell & First-Launch Onboarding
- Standalone **Tauri 2 + Rust + React 18 / Strict TypeScript** OLED-dark desktop workstation (`1440×900` default, `1100×700` minimum, `100%`–`200%` display scaling, Reduced Motion).
- 5-step **First-Launch Onboarding Wizard** with native Win32 Registry FFI hardware detection (zero `powershell.exe` or `cmd.exe` spawns), scoped tool discovery, and three setup modes (**Recommended**, **Custom**, **Use Existing**).
- Resizable panels, multi-tab workspace with split view (`Ctrl+\`), Command Palette (`Ctrl+K`), cross-workspace live Search, and syntax-highlighted Code Viewer.

### 2. Centralized Tool Manager, One-Click Auto-Fix & Permission-Gated Setup
- Tracks 31 components across 10 categories while strictly separating **Installed**, **Working**, and **Integrated** states.
- **One-Click Auto-Fix Engine (`Fix Health`, `Fix Integration`, `Fix All Issues`):** Wakes stopped WSL2 distros cleanly (null-stdio `--exec` with non-blocking bounded pipe readers), starts local loopback Ollama without model downloads, verifies REA bridge health, and binds REA-Sandbox / OS diagnostic tools with native `WinVerifyTrust` Authenticode checks.
- **Explicit User Permission Gate:** Missing dependencies always display official source, publisher, SHA-256 / GPG verification mechanism, download estimate, elevation scope, and command preview before installing via allowlisted Winget or Ubuntu APT.

### 3. Project Management & Pure-Rust Offline Mathematical / PE32+ Engine
- Atomic versioned `.antibits` project manifests with SHA-256 input fingerprinting, drift/missing detection, and async cancellable directory exploration. Original source files are never altered or executed.
- Pure-Rust, zero-unsafe offline binary core: Shannon entropy + 160-window curve, Chi-Square uniformity, lag-1 autocorrelation, Monte Carlo $\pi$, 64-hash MinHash Jaccard + 256-dim Byte Cosine structural diff, PE32/PE32+ sections, exploit mitigations (ASLR/DEP/CFG), ImpHash, native Authenticode, bounded seek-based hex inspector, and ASCII/UTF-16LE string extractor.

### 4. Controlled REA Engine Bridge, Visual Pipeline & Local AI Assistant
- Strict read-only fixed-argv WSL2 adapter for unmodified external **REA Controller V4** and **REA Autopilot V2** (`validate-path`, `classify`, `discover`, `inventory`, `adapters-status`, `toolchains`) plus offline-capable Reports viewer.
- Multi-stage **Visual Execution Pipeline** with approval gates, paginated structured logs, checkpoint resume, startup crash recovery, and safe-close confirmation dialog.
- **Local-Only AI Assistant (Ollama on `127.0.0.1`):** Streaming chat, model/context telemetry, prompt-injection isolation wrappers, and human-reviewed non-shell action proposals.

### 5. Clean-Room & Behavioral Trace Workbench (v0.1.0 Integrated)
- **Registry Footprint & Snapshot Diff:** Native Win32 `advapi32.dll` read-only scan of installed apps (`Uninstall` & `App Paths`) with Before vs After diffing.
- **Isolated Windows Sandbox Tracing & Differential Trace:** Generates strict `Networking=Disable` / `Input=ReadOnly` `.wsb` configs with staged `Procmon64`, parses CSV/JSON traces into files read/written, DLLs loaded, and registry keys accessed, and diffs Run A vs Run B.
- **Two-Wall Clean-Room Spec, Scaffold & Verified Build:** Synthesizes `CLEANROOM_SPEC.md`, `golden_tests.json`, and safe Wall-2 Local AI prompts, scaffolds isolated Rust or C11/CMake projects strictly outside original directories, and compiles + verifies structural equivalence against untouched originals.

### 6. AAA Core Security & Packaging
- Windows DPAPI secret vault (`crypt32.dll`), tamper-evident SHA-256 `audit_hash_chain`, single-instance OS mutex, redacted crash & support bundle export, zero telemetry, and Windows installer with embedded WebView2 Evergreen bootstrapper.
