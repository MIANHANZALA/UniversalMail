<div align="center">

# UniversalMail v3.0

**Ultra-fast, 100% local, encrypted multi-account email & unified calendar desktop client.**  
Built in native **Rust + Tauri v2 + Svelte 5** with an eye-comfort Graphite Liquid Glass interface.

[![Release](https://img.shields.io/badge/release-v3.0.0-111317?style=for-the-badge)](https://github.com/MIANHANZALA/UniversalMail/releases/tag/v3.0.0)
[![Rust](https://img.shields.io/badge/backend-100%25_Native_Rust-b7410e?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/runtime-Tauri_v2-24C8DB?style=for-the-badge&logo=tauri&logoColor=white)](https://tauri.app/)
[![Memory](https://img.shields.io/badge/RAM-~33_MB-178a4a?style=for-the-badge)](#why-universalmail-v30)
[![Telemetry](https://img.shields.io/badge/telemetry-ZERO-0a6fe0?style=for-the-badge)](#security--privacy-architecture)

</div>

---

## Visual Preview

<p align="center">
  <img src="screenshots/onboarding.png" alt="UniversalMail v3.0 Onboarding & 1-Click Provider Setup" width="100%" />
</p>

| Light Mode (Eye-Comfort Graphite) | Dark Mode (Eye-Comfort Slate) |
| :---: | :---: |
| <img src="screenshots/inbox-light.png" alt="UniversalMail Light Mode" width="100%" /> | <img src="screenshots/inbox-dark.png" alt="UniversalMail Dark Mode" width="100%" /> |

---

## Why UniversalMail v3.0?

Most modern desktop email clients wrap a full Chromium browser inside Electron, eat `400-900 MB` of RAM, or route your private emails through third-party cloud sync servers. **UniversalMail v3.0** runs directly on your machine in native Rust with zero cloud middlemen.

| Capability | UniversalMail v3.0 | Typical Electron / Cloud Clients |
| :--- | :--- | :--- |
| **Runtime & Memory** | Native Rust + WebView2 (**~33 MB RAM**) | Electron / Chromium (400-900 MB RAM) |
| **Cloud Relay / Tracking** | **Zero** (direct IMAP, SMTP, CalDAV, REST) | Often proxied through vendor servers |
| **Local Encryption** | **AES-256-GCM** + Win32 **DPAPI** master key | Plaintext SQLite or unencrypted cache |
| **Multi-Provider Support** | Gmail, Outlook, Zoho, iCloud, Hostinger, IMAP | Often Gmail-only or paid tiers |
| **Unified Calendar** | Full **2-Way** (Google, Outlook Graph, Zoho CalDAV) | Separate app or read-only |
| **Gmail 5-Tab Parity** | Native IMAP `X-GM-RAW` exact category sync | Generic flat list |
| **Startup Lock** | Optional **scrypt** local PIN lock | None |

---

## What Is New in Release 3 (v3.0.0)

### 1. 100% Native Rust + Tauri v2 Engine
- Standalone ~9.4 MB Windows executable with zero Node.js runtime required after build.
- Instant sub-millisecond full-text search via **SQLite FTS5** (`from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:starred`).
- Native Windows TLS (**SChannel**) with zero external OpenSSL dependencies.

### 2. Gmail-Grade Unified Inbox & Automation
- **5 Smart Tabs (Primary default):** `All | Primary | Payments | Updates | Promos | Social` synced directly against Gmail's native `X-GM-RAW` categories, plus smart local classification for Outlook, Zoho, and IMAP.
- **Custom Labels & Auto-Import:** Automatically imports your existing IMAP/Gmail labels into the sidebar on sync, plus custom color-coded labels.
- **Local Auto-Filter Rules:** Match `From`, `Domain`, or `Subject` to automatically move categories, apply labels, archive, or mark read across all accounts.
- **1-Click Unsubscribe:** Supports RFC 8058 One-Click HTTP POST with browser and `mailto:` fallback.

### 3. Full 2-Way Unified Calendar
- View all your accounts color-coded in **Month / Week / Day / Agenda** views (shortcut `G`).
- Create, edit, delete, and RSVP (`Yes / Maybe / No`) directly on **Google Calendar (REST v3)**, **Microsoft Outlook (Graph API)**, and **Zoho Mail (CalDAV)**.
- 1-click **Add to Calendar** on `.ics` email attachments and 1-click **Email-to-Calendar** scheduling from any thread.

### 4. Founder Productivity Pack & Ergonomics
- **Follow-Up Radar:** Set a 2d / 3d / 7d timer on any sent or active thread; if no reply arrives, it resurfaces to the top of Primary Inbox as unread.
- **Slash Templates (`/snippets`):** Type `/intro`, `/followup`, or `/call` + `Tab` inside Compose to expand reusable replies instantly.
- **Send Later:** Encrypted local scheduled send queue (`In 2 hours`, `Tomorrow 9:00 AM`, `Monday 9:00 AM`, or custom time).
- **Windows System Tray + Meeting Alerts:** Minimizes cleanly to the taskbar tray and alerts you 10 minutes before meetings with a 1-click **Join** button.
- **Native WebView2 Zoom & Draggable Panes:** Zoom cleanly (`Ctrl +` / `Ctrl -` / `Ctrl 0`) with zero scrollbar overflow, and click-drag column dividers to resize Sidebar, Message List, and Reader.
- **1-Click Encrypted Vault Backup:** Exports an online SQLite snapshot (`VACUUM INTO`) and DPAPI key straight to `Downloads`.

---

## Security & Privacy Architecture

```mermaid
flowchart LR
    U["UniversalMail Desktop (Rust + Tauri v2)"] -->|"Direct TLS / XOAUTH2"| G["Gmail IMAP / SMTP / Calendar"]
    U -->|"Direct TLS / Graph"| O["Outlook / M365"]
    U -->|"Direct TLS / CalDAV"| Z["Zoho / iCloud / Hostinger / IMAP"]
    U -->|"AES-256-GCM + AAD"| DB["Local SQLite FTS5 Vault"]
    K["Win32 DPAPI Master Key"] --> DB
```

- **Zero Hardcoded Secrets:** Bring your own free Desktop OAuth Client ID; credentials never leave your PC.
- **Hard-Pinned OAuth 2.0 + PKCE (`S256`):** Rejects any non-official Google or Microsoft OAuth host at runtime.
- **Sanitized Email Rendering:** All HTML is stripped of scripts, handlers, and CSS trackers via Rust `ammonia` and rendered inside an isolated Shadow DOM. Normal emails display images cleanly like Gmail; Spam keeps remote images blocked by default.

---

## Baby-Step Getting Started (Windows)

### Option A: Download Ready-to-Run Portable Binary (Fastest)

1. Go to [Releases -> v3.0.0](https://github.com/MIANHANZALA/UniversalMail/releases/tag/v3.0.0).
2. Download **`UniversalMail-v3.0.0-Windows-x64.zip`** and extract it to any folder.
3. Double-click **`UniversalMail.exe`** (keep `WebView2Loader.dll` in the same folder).

### Option B: Build from Source

See [QUICK_START.md](QUICK_START.md) for the complete beginner walkthrough, or run:

```powershell
# 1. One-time prerequisites (Node.js LTS, MinGW-w64 UCRT, Rust)
winget install --id OpenJS.NodeJS.LTS --scope user --accept-package-agreements --accept-source-agreements
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --scope user --accept-package-agreements --accept-source-agreements
winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements

# 2. Reopen PowerShell and set GNU target
rustup default stable-x86_64-pc-windows-gnu

# 3. Clone, build UI, and compile native Rust binary
git clone https://github.com/MIANHANZALA/UniversalMail.git
cd UniversalMail
npm install
npm run build
$env:CARGO_TARGET_DIR = "C:\universalmail-target"
cd src-tauri
cargo build --release
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + K` | Open Command Palette |
| `Ctrl + +` / `Ctrl + -` / `Ctrl + 0` | Native UI Zoom In / Out / Reset |
| `C` | Compose new message |
| `U` / `G` | Jump to Unified Inbox / Unified Calendar |
| `J` / `K` | Next / Previous conversation |
| `E` / `S` / `#` | Archive / Star / Trash |
| `/` (in Compose) + `Tab` | Expand Slash Template |

---

## Credits

- **Original Author & Maintainer:** [Mian Hanzala](https://github.com/MIANHANZALA)
- **Release 3 (v3.0.0) Native Rust Rewrite, Unified Calendar, Productivity Pack & Security Hardening:** Anonymous Contributor

## License

Released under the [LICENSE](LICENSE) in this repository.
