# Contributing to Antibits

Thank you for helping improve **Antibits**! Community contributions—bug reports, documentation improvements, analyzer enhancements, toolchain adapters, UI polish, and clean-room workflow improvements—are warmly welcome.

## Scope & Policy

All contributions must respect Antibits' core engineering and legal boundaries:
- Strictly authorized software analysis, diagnostics, compatibility testing, and clean-room engineering.
- **No** DRM/licensing bypasses, credential extraction, anti-tamper evasion, telemetry/analytics, or unrestricted shell execution endpoints.
- **Zero** hardcoded machine-specific paths or personal credentials.

## Licensing of Contributions

By submitting a pull request to this repository, you agree that your contribution is licensed under the project's **GNU Affero General Public License v3.0 (AGPL-3.0)** (see [LICENSE](LICENSE)).

## Development Setup

### Prerequisites
- Windows 11 x64
- Node.js 20+ & npm
- Rust 1.80+ (`rustup`, MSVC Build Tools)

### Running Locally
```powershell
npm install
npm run tauri dev
```

### Mandatory 7-Gate Verification Before Opening a PR
Run the automated verification pipeline from the repository root:
```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\verify-all.ps1
```

All 7 gates must pass with zero warnings:
1. `tsc --noEmit` (strict TypeScript)
2. `eslint .`
3. `vitest run`
4. `cargo fmt --check`
5. `cargo clippy --all-targets -- -D warnings`
6. `cargo test`
7. `npm run build`

## Submitting Changes
1. Fork `https://github.com/avda-d-elaha/Antibits` and create a descriptive feature branch.
2. Keep commits focused, modular, and reversible.
3. Add unit or integration tests for new backend commands or UI features.
4. Open a Pull Request describing what changed, why, and how it was verified.
