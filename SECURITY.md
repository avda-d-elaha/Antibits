# Security Policy

## Security Architecture Commitments

Antibits is engineered with a least-privilege, local-first security model:
- **Zero Arbitrary Shell Execution:** Neither the frontend UI nor the local AI assistant can invoke system shells (`powershell.exe` / `cmd.exe`). All OS calls use fixed, compiled-in argument vectors or native Win32 FFI.
- **Read-Only Binary Inspection:** Importing or analyzing `.exe` / `.dll` files never executes them on the host OS and never alters original source inputs.
- **Strict Path Validation:** All IPC filesystem paths reject relative paths, control characters, and `..` directory traversal.
- **Explicit Approval Gates:** Installations, hardware-isolated Windows Sandbox launches, and clean-room builds require explicit user confirmation.
- **Zero Telemetry:** All project manifests, SQLite data, DPAPI-encrypted secrets, audit hash chains, and local Ollama chats stay strictly on your machine.

## Reporting a Vulnerability

If you discover a security vulnerability in Antibits (for example, an IPC validation bypass, path traversal issue, prompt-injection escape, or installer integrity bug):

1. **Do not** open a public issue with exploit details.
2. Report it privately using GitHub **Security Advisories** at:  
   `https://github.com/avda-d-elaha/Antibits/security/advisories/new`
3. Include reproduction steps, affected version, and suggested mitigation if available.

We aim to acknowledge responsible security reports promptly and publish coordinated fixes with credit to the reporter.
