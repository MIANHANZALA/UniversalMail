<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="UniversalMail Logo" width="96" height="96" />

# UniversalMail

**A lightweight, secure, open-source Windows desktop email client for managing multiple Gmail accounts in one clean interface.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Windows 10/11 x64](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6.svg)](INSTALL.md)
[![Built with Tauri 2 + Rust + Svelte 5](https://img.shields.io/badge/Stack-Tauri%202%20%7C%20Rust%20%7C%20Svelte%205-orange.svg)](docs/ARCHITECTURE.md)
[![Windows Build](https://github.com/MIANHANZALA/UniversalMail/actions/workflows/build-windows.yml/badge.svg)](https://github.com/MIANHANZALA/UniversalMail/actions/workflows/build-windows.yml)

[**Download Latest Release (Windows)**](https://github.com/MIANHANZALA/UniversalMail/releases/latest) · [**Quick Start Guide**](QUICK_START.md) · [**Full Install & OAuth Setup**](INSTALL.md) · [**Privacy**](PRIVACY.md) · [**Security**](SECURITY.md)

</div>

---

## Screenshots

| Unified Inbox (Dark Theme) | Light Theme |
|---|---|
| ![UniversalMail Unified Inbox Dark](screenshots/inbox-dark.png) | ![UniversalMail Unified Inbox Light](screenshots/inbox-light.png) |

| Compose Window | Sync & App Settings |
|---|---|
| ![UniversalMail Compose](screenshots/compose.png) | ![UniversalMail Settings](screenshots/settings.png) |

> *Screenshots use fictional demo data.*

---

## Why UniversalMail?

UniversalMail is built exclusively for **Gmail** using Google's official **Gmail REST API v1**. Instead of running heavy browser tabs or paying for third-party cloud email relays, UniversalMail runs 100% locally on Windows with encrypted storage and direct Google OAuth 2.0.

### Key Features

- **Unlimited Dynamic Gmail Account Tabs**: Connect multiple Gmail accounts, switch between them in milliseconds, and drag-and-drop tabs into any custom order.
- **Unified Inbox**: View and filter messages across all connected Gmail accounts by account, unread status, starred, attachments, or date range.
- **Encrypted Local Storage (SQLCipher + FTS5)**: Emails, metadata, settings, snoozes, and full-text search indexes are stored locally in an AES-256 SQLCipher database with database-backed FTS5 operator search (`from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:read`, `is:starred`, `after:`, `before:`, `label:`) and cursor-based pagination.
- **Windows Credential Manager Protection**: OAuth access/refresh tokens, the 256-bit database key, and the AES-256-GCM attachment cache key are stored in Windows Credential Manager (DPAPI) — never in plaintext files or SQLite.
- **Strict OAuth Endpoint Validation**: Only `https://accounts.google.com/o/oauth2/v2/auth` and `https://oauth2.googleapis.com/token` are permitted.
- **Adaptive Zero-Cost Sync & Snooze Recovery**: Uses the Gmail History API (`messagesAdded`, `messagesDeleted`, `labelsAdded`, `labelsRemoved`) with `Fast`, `Balanced`, `Battery Saver`, and `Custom` sync profiles, `Retry-After` rate-limit handling, and persistent UTC snooze wake-ups.
- **Complete Thread View & Native Windows Notifications**: Expand/collapse multi-message threads chronologically with lazy body loading, native Save As attachment dialogs, and Windows desktop notifications (sender + subject only).
- **Privacy-First Rendering**: HTML bodies are sanitized in Rust (`ammonia`), and remote tracking images are held in `data-remote-src` until you explicitly click **Load images**.
- **Real Account Removal**: Revokes Google OAuth access (best-effort), deletes Windows Credential Manager tokens, stops sync workers, and atomically purges local account data.
- **Native Windows Experience**: NSIS installer with Desktop & Start Menu shortcuts, portable ZIP option, SHA-256 download verification (`SHA256SUMS.txt`), single-instance window focus, and remembered window size/position.

---

## Technology Stack

- **Desktop Shell**: [Tauri 2](https://v2.tauri.app/) (WebView2 on Windows)
- **Backend**: Rust (`tokio`, `reqwest`, `sqlx`, `ammonia`, `keyring`)
- **Database**: SQLite + **SQLCipher** (AES-256) + **FTS5** full-text search
- **Frontend**: Svelte 5, TypeScript, Tailwind CSS 4, Lucide icons

---

## Compatibility

- **Operating System**: Windows 10 and Windows 11 (64-bit / x64)
- **Runtime**: Microsoft Edge WebView2 (pre-installed on Windows 11 and modern Windows 10)
- **No developer tools required** for end users (no Node.js, Rust, or PowerShell needed)

---

## Quick Start

1. Go to [**Releases**](https://github.com/MIANHANZALA/UniversalMail/releases/latest) and download **`UniversalMail-Setup.exe`** (or `UniversalMail-Portable.zip`) along with **`SHA256SUMS.txt`** to verify your download (`Get-FileHash UniversalMail-Setup.exe -Algorithm SHA256`).
2. Follow the [**Quick Start Guide**](QUICK_START.md) to install and launch UniversalMail.
3. Configure your own Google Desktop OAuth JSON (`google-oauth.json`) using the step-by-step instructions in [**INSTALL.md**](INSTALL.md), then click **+** in UniversalMail to sign in with Google.

---

## Security & Privacy Summary

- **100% Local-First**: UniversalMail has no backend server and collects zero telemetry.
- **Direct Google Connection**: Communicates only with `accounts.google.com`, `oauth2.googleapis.com`, and `gmail.googleapis.com`.
- **Fail-Closed Encryption**: Startup aborts if SQLCipher is inactive rather than falling back to unencrypted SQLite.
- **Public OAuth Model**: UniversalMail does not embed developer OAuth credentials. Each user supplies their own Google Desktop OAuth configuration file (`credentials/google-oauth.example.json` shows the format).

Read the full details in [SECURITY.md](SECURITY.md) and [PRIVACY.md](PRIVACY.md).

---

## Documentation

- [QUICK_START.md](QUICK_START.md) — Simple 9-step guide for Windows users
- [INSTALL.md](INSTALL.md) — Detailed installation, Google OAuth setup, troubleshooting & uninstall
- [CONTRIBUTING.md](CONTRIBUTING.md) — Building from source, running tests & pull requests
- [SECURITY.md](SECURITY.md) — Threat model & responsible vulnerability disclosure
- [PRIVACY.md](PRIVACY.md) — Data handling & network communication details
- [CHANGELOG.md](CHANGELOG.md) — Release history
- [Architecture & Design Docs](docs/ARCHITECTURE.md) — [Database](docs/DATABASE.md) · [Gmail API](docs/GMAIL_API.md) · [Performance](docs/PERFORMANCE.md) · [Feature Matrix](docs/GMAIL_FEATURE_MATRIX.md)

---

## Contributing & License

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md) before opening a pull request.

Licensed under the [MIT License](LICENSE). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled open-source dependency notices (including OpenSSL and SQLCipher).
