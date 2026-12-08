# UniversalMail v2.0

**A fast, 100% local, privacy-first multi-account email & unified calendar desktop client built in native Rust + Tauri v2 + Svelte 5.**

UniversalMail connects your Gmail, Outlook / Microsoft 365, Zoho Mail, Apple iCloud, Hostinger, and custom IMAP/SMTP accounts into a single encrypted desktop workspace that runs in **~33 MB RAM** with zero cloud relays, zero telemetry, and zero third-party tracking servers.

---

## What Is New in v2.0

- **100% Native Rust + Tauri v2 Backend:** Compiled native binary (~9.4 MB) with Windows WebView2 rendering, ~33 MB RAM footprint, and zero Electron/Node runtime overhead.
- **Zero-Cloud Local Encrypted Vault:** Emails, attachments, OAuth tokens, and calendar notes are encrypted at rest with **AES-256-GCM** using a master key sealed to your Windows login via native Win32 **DPAPI** (`CryptProtectData`), plus optional **scrypt** startup PIN lock.
- **Exact Gmail 5-Tab Split Inbox:** Automatic **Primary | Payments | Updates | Promos | Social** sorting using native Gmail IMAP `X-GM-RAW` category parity plus smart local classification for Outlook, Zoho, and IMAP accounts.
- **Full 2-Way Unified Calendar:** View and manage Google Calendar (REST v3), Microsoft Outlook Calendar (Graph API), Zoho Mail (CalDAV), and `.ics` email invites in **Month / Week / Day / Agenda** views.
- **Custom Labels & Auto-Filter Rules:** Auto-imports existing IMAP/Gmail labels on sync, supports custom color-coded labels, and lets you create local auto-filter rules (`From / Domain / Subject` -> category, label, archive, mark read).
- **Founder Productivity Pack:**
  - **1-Click Unsubscribe** (RFC 8058 One-Click POST + browser/mailto fallback)
  - **Follow-Up Radar** ("Remind me in 2d / 3d / 7d if no reply")
  - **Slash Templates (`/snippets`)** (type `/intro` + `Tab` in Compose)
  - **Send Later** (encrypted local scheduled send queue)
  - **Email-to-Calendar** 1-click meeting scheduling
  - **Windows System Tray** + 10-minute meeting alerts
  - **Native WebView2 Zoom** (`Ctrl +` / `Ctrl -` / `Ctrl 0`) & **Draggable Pane Resizers**
  - **1-Click Encrypted Vault Backup** (`VACUUM INTO` snapshot to Downloads)

---

## Security & Privacy Guarantees

- **Direct Provider Connections Only:** Connects directly from your PC to `imap.gmail.com`, `outlook.office365.com`, `imappro.zoho.com`, `imap.mail.me.com`, etc. No relay server sits between you and your mail.
- **Hard-Pinned OAuth 2.0 + PKCE (`S256`):** Only accepts official Google (`accounts.google.com`, `oauth2.googleapis.com`) and Microsoft (`login.microsoftonline.com`) OAuth endpoints with ephemeral loopback callbacks.
- **Bring Your Own OAuth Credentials:** Never ships shared or hardcoded OAuth secrets in the repository. Each user creates their own free Desktop OAuth Client ID.
- **Strict HTML Sanitization:** Incoming HTML is sanitized in Rust via `ammonia` inside an isolated Shadow DOM; remote images in Spam are blocked by default.

---

## Baby-Step Quick Start (Windows)

See [QUICK_START.md](QUICK_START.md) for the complete beginner walkthrough, or follow these steps:

### 1. Install Prerequisites (One-Time)

Open PowerShell and run:

```powershell
winget install --id OpenJS.NodeJS.LTS --scope user --accept-package-agreements --accept-source-agreements
winget install --id BrechtSanders.WinLibs.POSIX.UCRT --scope user --accept-package-agreements --accept-source-agreements
winget install --id Rustlang.Rustup --scope user --accept-package-agreements --accept-source-agreements
```

Close and reopen PowerShell, then set the GNU toolchain:

```powershell
rustup default stable-x86_64-pc-windows-gnu
```

### 2. Clone & Build

```powershell
git clone https://github.com/MIANHANZALA/UniversalMail.git
cd UniversalMail
npm install
npm run build
```

### 3. Compile Native Desktop App

```powershell
$env:CARGO_TARGET_DIR = "C:\universalmail-target"
cd src-tauri
cargo build --release
```

Your standalone app is compiled at `C:\universalmail-target\release\universalmail.exe` (keep `WebView2Loader.dll` from the same folder next to it if you move it).

### 4. Connect Your Accounts

- **Gmail (1-Click OAuth):** Create a free Desktop OAuth JSON in [Google Cloud Console](https://console.cloud.google.com) (enable Gmail API + Google Calendar API, add your emails as Test Users), click **Upload client_secret.json** inside UniversalMail, and sign into all your Gmail accounts in 1 click each.
- **Outlook / Microsoft 365:** Register a free Public Client app (`http://127.0.0.1`) in [Azure App Registrations](https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade) and paste the Application (client) ID.
- **Zoho Mail / Apple iCloud / Hostinger / IMAP:** Generate an App Password in your provider's security settings and connect directly.

---

## Credits

- **Original Author & Maintainer:** [Mian Hanzala](https://github.com/MIANHANZALA)
- **v2.0 Architecture, Rust Rewrite, Unified Calendar & Security Hardening:** Anonymous Contributor

## License

Released under the [LICENSE](LICENSE) in this repository.
