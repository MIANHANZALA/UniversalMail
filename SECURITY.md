# Security Policy & Architecture

## Reporting a Vulnerability

**Please do NOT report security vulnerabilities, exposed credentials, or exploit details in public GitHub Issues.**

If you discover a security vulnerability in UniversalMail:

1. Use **GitHub Security Advisories** (**Security** tab -> **Advisories** -> **Report a vulnerability**) on this repository to submit a private report.
2. Include steps to reproduce, affected version, and potential impact.
3. Allow reasonable time for triage and a fix before public disclosure.

---

## Security Architecture

Email is untrusted external input. UniversalMail enforces defense in depth across authentication, storage, rendering, attachments, and IPC:

| Threat Vector | Mitigation |
|---|---|
| **Malicious HTML / XSS in Email Body** | All email HTML is sanitized in Rust via `ammonia` before reaching WebView2. `<script>`, `<iframe>`, `<object>`, `<embed>`, `<form>`, inline `on*` handlers, and `javascript:` / `data:` URLs are stripped. Enforced with strict Tauri CSP. |
| **Tracking Pixels & IP Leakage** | Remote external images (`http://`, `https://`) are blocked by default (`block_remote_images: true`). Users must explicitly click **Load images** per message. |
| **OAuth Token Theft** | Access and refresh tokens are stored exclusively in **Windows Credential Manager** (protected by Windows DPAPI). Tokens are never written to SQLite, `localStorage`, logs, or sent over Tauri IPC. |
| **OAuth Interception / CSRF** | Uses the system browser (never an embedded WebView), ephemeral loopback listener (`127.0.0.1:0`), PKCE (`S256` with 64-byte CSPRNG verifier), and 32-byte CSPRNG `state` checked in constant time. |
| **Local Database Exposure** | All cached emails, metadata, and FTS5 indexes are stored in a **SQLCipher AES-256 encrypted SQLite database**. The 256-bit database key is generated on first run and stored in Windows Credential Manager. Startup fails closed if `PRAGMA cipher_version` is inactive. |
| **Malicious Attachments & Path Traversal** | Filenames are sanitized (stripping `..`, path separators, control chars, Windows reserved names) and saved under `%LOCALAPPDATA%\UniversalMail\attachments\<account_id>\` without auto-execution. |
| **Desktop OAuth Client Model** | UniversalMail uses a user-supplied Google Desktop OAuth client (`installed`). Per Google's native-app OAuth behavior, any secret in a desktop JSON cannot be treated as confidential across distributed binaries; therefore UniversalMail never embeds developer credentials and lets each user supply their own `google-oauth.json`. |
