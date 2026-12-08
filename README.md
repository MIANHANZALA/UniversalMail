<div align="center">

# UniversalMail v3.1

### Stop burning 800 MB of RAM on browser tabs just to read your email.

**UniversalMail** is a blazing-fast, 100% local, zero-cloud desktop email & unified calendar client built in **Native Rust + Tauri v2 + Svelte 5**.  
Manage 10+ Gmail, Outlook, Zoho, Apple iCloud, Hostinger, and custom IMAP accounts in one encrypted workspace running at **~33 MB RAM**.

[![Release v3.1.0](https://img.shields.io/badge/Release-v3.1.0-111317?style=for-the-badge)](https://github.com/MIANHANZALA/UniversalMail/releases/tag/v3.1.0)
[![Native Rust](https://img.shields.io/badge/Engine-100%25_Native_Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![RAM Footprint](https://img.shields.io/badge/Memory-~33_MB_RAM-178a4a?style=for-the-badge)](#why-switch-to-universalmail)
[![Zero Cloud](https://img.shields.io/badge/Cloud_Relays-ZERO-0a6fe0?style=for-the-badge)](#security--privacy-first)
[![Open Source](https://img.shields.io/badge/License-Open_Source-6e40c9?style=for-the-badge)](LICENSE)

[**Download Windows x64 Portable (.zip)**](https://github.com/MIANHANZALA/UniversalMail/releases/tag/v3.1.0) · [**5-Minute Setup Guide**](QUICK_START.md) · [**Changelog**](CHANGELOG.md)

</div>

---

## See UniversalMail v3.1 in Action

### Unified Inbox (5 Smart Gmail Tabs, Custom Labels, Multi-Account Switcher & Native Zoom)
<p align="center">
  <img src="screenshots/inbox-light.png" alt="UniversalMail v3.1 Unified Inbox" width="100%" />
</p>

### Zero-Friction 1-Click Multi-Provider Onboarding
<p align="center">
  <img src="screenshots/onboarding.png" alt="UniversalMail v3.1 Multi-Provider Onboarding" width="100%" />
</p>

---

## Why Switch to UniversalMail?

Every mainstream "modern" mail app either eats a gigabyte of RAM inside Electron, charges $20-$30/month, or pipes your private messages through third-party servers. **UniversalMail v3.1** gives you Superhuman-grade speed, Gmail-grade accuracy, and institutional local encryption for free.

| Feature | UniversalMail v3.1 | Electron / Web Mail Apps |
| :--- | :--- | :--- |
| **Memory Footprint** | **~33 MB RAM** (Native Rust + WebView2) | 450 MB - 1.2 GB RAM |
| **Search Latency** | **< 1 ms** (Local SQLite FTS5 index) | Network-bound |
| **Privacy & Telemetry** | **100% Local**, zero cloud relays, zero tracking | Vendor cloud sync & analytics |
| **Encryption at Rest** | **AES-256-GCM** + Win32 **DPAPI** hardware-bound key | Unencrypted local cache |
| **Multi-Account Scale** | Built for **10+ accounts** (searchable dropdown switcher) | Tab clutter & slow switching |
| **Gmail 5-Tab Parity** | Native IMAP `X-GM-RAW` exact category sync | Flat inbox or noisy guesses |
| **Unified Calendar** | **Full 2-Way** (Google, Outlook Graph, Zoho CalDAV) | Separate app or read-only |
| **Price** | **Free & Open Source** | $15 - $30 / month |

---

## Built for Power Users, Founders & Multi-Inbox Workflows

- **Exact Gmail 5-Tab Split Inbox:** Opens directly on **Primary**, with **Payments**, **Updates**, **Promos**, and **Social** tabs synced directly against Gmail's native `X-GM-RAW` categories (fetching your latest Primary messages per account even behind hundreds of promotions).
- **Full 2-Way Unified Calendar (`G`):** Manage Google Calendar (REST v3), Microsoft Outlook (Graph API), Zoho Mail (CalDAV), and `.ics` invites in **Month / Week / Day / Agenda** views with 1-click **Email-to-Calendar** scheduling and RSVP buttons.
- **Custom Labels & Auto-Filter Rules:** Automatically imports your existing IMAP/Gmail labels on sync, plus custom color-coded labels and local auto-filter rules (`From / Domain / Subject` -> category, label, archive, mark read).
- **Follow-Up Radar:** Set a 2d / 3d / 7d timer when you send an email; if nobody replies in time, UniversalMail pops the thread back to the top of Primary Inbox as unread.
- **Slash Templates (`/snippets`) & Send Later:** Type `/intro`, `/followup`, or `/call` + `Tab` in Compose to expand reusable replies, and schedule emails locally in an encrypted queue (`In 2 hours`, `Tomorrow 9:00 AM`, `Monday 9:00 AM`, or custom time).
- **1-Click Unsubscribe:** Real RFC 8058 One-Click HTTP POST with instant browser/mailto fallback.
- **Windows System Tray + 10-Min Meeting Alerts:** Minimizes silently to your taskbar tray and fires native Windows alerts before calendar meetings with a 1-click **Join** link.
- **Native WebView2 Zoom & Draggable Panes:** Scale the entire UI smoothly (`Ctrl +` / `Ctrl -` / `Ctrl 0`) with zero broken scrollbars, and click-drag column dividers to customize panel widths.
- **1-Click Encrypted Vault Backup:** Exports an online SQLite snapshot (`VACUUM INTO`) and DPAPI key straight to `Downloads`.

---

## Security & Privacy First

```mermaid
flowchart LR
    App["UniversalMail v3.1 (Native Rust)"] -->|"Direct TLS / XOAUTH2"| Gmail["Gmail IMAP / SMTP / Calendar"]
    App -->|"Direct TLS / Graph"| Outlook["Outlook / Microsoft 365"]
    App -->|"Direct TLS / CalDAV"| Other["Zoho / iCloud / Hostinger / IMAP"]
    App -->|"AES-256-GCM + AAD"| Vault["Local SQLite FTS5 Vault"]
    DPAPI["Win32 DPAPI Master Key"] --> Vault
```

- **Zero Secrets in Repo:** No hardcoded API keys, OAuth client secrets, or user databases exist anywhere in this repository. Every user brings their own free Desktop OAuth Client ID.
- **Hard-Pinned OAuth 2.0 + PKCE (`S256`):** Blocks any redirect or token exchange outside official Google (`accounts.google.com`, `oauth2.googleapis.com`) and Microsoft (`login.microsoftonline.com`) endpoints.
- **Safe Email Rendering:** HTML is sanitized in Rust via `ammonia` inside an isolated Shadow DOM; normal emails display images automatically like Gmail while Spam keeps remote images blocked.

---

## Quick Start (Zero Experience Required)

### Option 1: Portable Windows Download (10 Seconds)
1. Open [**Release v3.1.0**](https://github.com/MIANHANZALA/UniversalMail/releases/tag/v3.1.0).
2. Download **`UniversalMail-v3.1.0-Windows-x64.zip`** and extract it.
3. Double-click **`UniversalMail.exe`** (keep `WebView2Loader.dll` in the same folder).

### Option 2: Build From Source
Follow the baby-step walkthrough in [**QUICK_START.md**](QUICK_START.md), or run:

```powershell
# 1. Install Node.js LTS, MinGW-w64 UCRT, and Rust (one-time)
winget install --id OpenJS.NodeJS.LTS --scope user --accept-package-agreements --accept-source-agreements
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --scope user --accept-package-agreements --accept-source-agreements
winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements

# 2. Reopen PowerShell and set target
rustup default stable-x86_64-pc-windows-gnu

# 3. Clone and compile
git clone https://github.com/MIANHANZALA/UniversalMail.git
cd UniversalMail
npm install
npm run build
$env:CARGO_TARGET_DIR = "C:\universalmail-target"
cd src-tauri
cargo build --release
```

---

## Credits

- **Creator & Maintainer:** [Mian Hanzala](https://github.com/MIANHANZALA)
- **v3.1.0 Native Rust Rewrite, Unified Calendar, Productivity Suite & Security Hardening:** Anonymous Contributor

## License

Open-source under the [LICENSE](LICENSE) in this repository.
