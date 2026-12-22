<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/antibits-logo-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/antibits-logo-light.svg" />
    <img alt="Antibits — Authorized Software Analysis & Clean-Room Workstation by PeerG" src="docs/assets/antibits-logo-dark.svg" width="600" />
  </picture>
</p>

<p align="center">
  <strong>Standalone, local-first Windows 11 desktop workstation for authorized software analysis, binary diagnostics, environment remediation, and two-wall clean-room engineering.</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-AGPL--3.0-00E5A3?style=flat-square" alt="AGPL-3.0 License" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2011%20x64-0091FF?style=flat-square" alt="Windows 11 x64" />
  <img src="https://img.shields.io/badge/Stack-Tauri%202%20%7C%20Rust%20%7C%20React%2018-111827?style=flat-square" alt="Tauri 2 Rust React" />
  <img src="https://img.shields.io/badge/Telemetry-Zero%20%28Local--First%29-10B981?style=flat-square" alt="Zero Telemetry" />
  <img src="https://img.shields.io/badge/Founded%20by-PeerG-0F172A?style=flat-square" alt="PeerG" />
</p>

---

> **LEGAL DISCLAIMER & AUTHORIZED USE ONLY**  
> **Antibits** is built and distributed strictly for **authorized software engineering, security diagnostics, compatibility verification, legacy migration, and clean-room software development**. It contains **zero** DRM/licensing bypasses, credential extractors, or anti-tamper evasion tools.  
> This software is provided **"AS IS"** without warranty of any kind. The founder (**PeerG**) and contributors accept **zero liability** for any illegal, unauthorized, or improper use. Every user is solely responsible for ensuring lawful authorization before inspecting or testing any software. Read the full [DISCLAIMER.md](DISCLAIMER.md) and [AGPL-3.0 LICENSE](LICENSE).

---

## Why Antibits Exists

Software engineers, reverse-engineering researchers, and compatibility teams routinely juggle dozens of disconnected CLI tools—Windows runtimes, WSL2 toolchains, portable Windows Sandbox diagnostics, static binary analyzers, Ghidra/REA pipelines, and local LLMs—burning hours on broken environments, manual path translation, and scattered reports.

**Antibits** unifies the entire authorized workflow inside one fast, least-privilege, IDE-grade Windows 11 desktop application:
- Automatically detects your machine's existing tools and reuses them without duplicating installations.
- Repairs degraded tool health or broken integrations with **one click**, while asking **explicit user permission** before downloading any missing package.
- Inspects Windows executables and DLLs **strictly read-only** using a zero-unsafe pure-Rust mathematical & PE32/PE32+ binary core—without ever executing imported files on your host OS.
- Orchestrates hardware-isolated Windows Sandbox behavioral traces and **Two-Wall Clean-Room** specifications, scaffolds, and equivalence builds alongside your existing **local Ollama** AI models.

---

## Core Subsystems & Features

| # | Subsystem | Capabilities |
| :-: | --- | --- |
| **1** | **First-Launch Setup & System Discovery** | Native Win32 Registry FFI hardware/OS/WSL2/Virtualization/Sandbox/Ollama profiling (zero `powershell.exe` spawns), scoped tool discovery, and Recommended / Custom / Use Existing setup modes. |
| **2** | **Centralized Tool Manager & 1-Click Auto-Fix** | Tracks 31 components across 10 categories while strictly separating **Installed**, **Working**, and **Integrated** states. One-click `Fix Health`, `Fix Integration`, and `Fix All Issues (N)` plus permission-gated official Winget/APT setup with SHA-256/GPG verification. |
| **3** | **Project Management (`.antibits`)** | Atomic JSON workspace manifests stored separately from original files, SHA-256 input fingerprinting, drift/missing file detection, async cancellable directory tree explorer, and syntax-highlighted read-only code viewer. |
| **4** | **Pure-Rust Offline Mathematical & PE32+ Engine** | Runs 100% offline with zero external dependencies: Shannon entropy + 160-point sliding curve, Pearson's Chi-Square uniformity, lag-1 serial autocorrelation, Monte Carlo $\pi$, 64-hash MinHash Jaccard + 256-dim Byte Cosine structural diff, PE32/PE32+ header & exploit mitigation audit (`ASLR`/`DEP`/`CFG`/`RWX`), ImpHash, native `WinVerifyTrust` Authenticode check, bounded seek-based hex inspector, and ASCII/UTF-16LE strings. |
| **5** | **Clean-Room & Behavioral Trace Workbench** | Native Win32 `advapi32.dll` Installed Apps & Registry Footprint Inspector (Before/After diff), locked-down Windows Sandbox `.wsb` generator (`Networking=Disable`, `Input=ReadOnly`) + Procmon CSV/JSON parser + **Differential Tracing (Run A vs. Run B)**, **Two-Wall Clean-Room** spec (`CLEANROOM_SPEC.md`, `golden_tests.json`) + isolated Rust or C11/CMake project scaffolder, and explicitly approved compilation with pure-Rust equivalence verification. |
| **6** | **Controlled External Engine Bridge (Optional REA)** | Strict read-only, fixed-argv WSL2 bridge (`wsl.exe --exec`) to external REA Controller & REA Autopilot installations without modifying the engine. Works cleanly in offline mode when no external engine is installed. |
| **7** | **Visual Execution Pipeline & Checkpoints** | Multi-stage job tracker with explicit pre-execution approval gates, honest states (never simulates pause/resume), paginated structured logs, cooperative stop, checkpoint resume, startup crash recovery, and safe-close confirmation dialog. |
| **8** | **Local-Only AI Assistant (Ollama)** | Connects strictly over loopback (`127.0.0.1:11434`) to your already-installed local Ollama models (never auto-downloads models). Streaming chat, token telemetry, prompt-injection isolation wrappers, and human-approved non-shell action proposals. |
| **9** | **AAA Core Security & Auditability** | Strict single-instance OS mutex lock, Windows DPAPI secret vault (`crypt32.dll`), tamper-evident SHA-256 `audit_hash_chain`, Content Security Policy, redacted crash & support bundle export, and zero cloud telemetry. |

---

## Where Antibits Can Be Used

- **Binary Triage & Security Auditing:** Inspect `.exe`/`.dll` entropy curves, packer anomalies, Authenticode signatures, and exploit mitigations read-only without executing unknown binaries.
- **Release & Build Equivalence Verification:** Diff two builds using MinHash Jaccard, Byte Cosine, per-section entropy deltas, and import/export ABI overlap.
- **Installed App & Runtime Behavior Diagnostics:** Snapshot Windows `Uninstall`/`App Paths` registry footprints before and after installs, and trace file/DLL/registry accesses inside hardware-isolated Windows Sandbox VMs.
- **Authorized Clean-Room Re-Engineering & Legacy Migration:** Document observed interfaces and behaviors (Wall 1), scaffold isolated Rust or C11/CMake replacements (Wall 2), collaborate with local Ollama models safely, and verify compiled output against untouched reference originals.
- **Air-Gapped & Regulated Developer Workstations:** Operate 100% offline with cryptographic audit proof of every remediation and diagnostic action.

---

## Installation & Quick Start (Fresh Setup)

### Option A — Windows Installer (Recommended)
1. Download the latest release from **[GitHub Releases](https://github.com/avda-d-elaha/Antibits/releases)**:
   - **`Antibits_0.1.0_x64-setup.exe`** — Native Obsidian graphical installer with **custom install directory picker**, AGPL-3.0 & Legal Disclaimer acceptance, Start Menu/Desktop shortcuts, and WebView2 runtime check.
   - **`Antibits_0.1.0_x64_en-US.msi`** — Standard Windows MSI package for enterprise deployment.
2. Verify your download against **`CHECKSUMS.sha256`**:
   ```powershell
   Get-FileHash .\Antibits_0.1.0_x64-setup.exe -Algorithm SHA256
   ```
3. Run the installer, choose your preferred installation directory, review & accept the AGPL-3.0 license and legal disclaimer, and click **Launch Antibits**.
4. On first launch, Antibits automatically opens the **5-Step Setup Wizard** to detect your system's existing tools and let you pick **Recommended**, **Custom**, or **Use Existing** mode.

*(Note: Community v0.1.0 installers are unsigned open-source builds; Windows SmartScreen may display an "Unknown publisher" notice until signed with a code-signing certificate.)*

### Option B — Build From Source
```powershell
git clone https://github.com/avda-d-elaha/Antibits.git
cd Antibits
npm install

# Run full 7-gate verification suite (TypeScript, ESLint, Vitest, rustfmt, Clippy, Cargo tests, Vite build)
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\verify-all.ps1

# Launch live desktop app in development mode
npm run tauri dev

# Build production release binary & MSI installer
npx.cmd tauri build
```

---

## Documentation

- **Complete 20-Page User Manual & Developer Guide:** [docs/Antibits_v0.1.0_Manual.pdf](docs/Antibits_v0.1.0_Manual.pdf)
- **Architecture Overview:** [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- **Project Manifest Schema (`.antibits`):** [docs/PROJECT_MANIFEST_SCHEMA.md](docs/PROJECT_MANIFEST_SCHEMA.md)
- **Engine Bridge Contract:** [docs/ENGINE_BRIDGE_CONTRACT.md](docs/ENGINE_BRIDGE_CONTRACT.md)
- **Release Notes & Known Limitations:** [docs/RELEASE_NOTES.md](docs/RELEASE_NOTES.md) · [docs/KNOWN_LIMITATIONS.md](docs/KNOWN_LIMITATIONS.md)

---

## Community & Contributing

Antibits is open-source, so developers and researchers everywhere can improve it together.
- **Found a bug or have an idea?** Open an issue via our [Issue Templates](https://github.com/avda-d-elaha/Antibits/issues/new/choose).
- **Want to add an analyzer, toolchain adapter, or UI improvement?** Read [CONTRIBUTING.md](CONTRIBUTING.md) and open a Pull Request!
- Currently in testing.
- **Security disclosures:** See [SECURITY.md](SECURITY.md).

---

## Credits & License

- **Founder & Developer:** **PeerG**
- **Repository:** [https://github.com/avda-d-elaha/Antibits](https://github.com/avda-d-elaha/Antibits)
- **License:** [GNU Affero General Public License v3.0 (AGPL-3.0)](LICENSE) — Copyright © 2026 **PeerG**. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for open-source dependency attributions.
