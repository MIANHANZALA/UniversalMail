# Changelog

## v3.1.0 (Release 4) - Deduplication, Thread Stitching, Unified Folders & Default Tab

### Bug Fixes & Improvements
- **Zero Duplicate Emails & Sent Echoes (dedupMessagesV1):** Deduplicates messages per account by fc_message_id across INBOX, [Gmail]/All Mail, and [Gmail]/Sent Mail, preserves the highest-priority folder (Inbox > Sent > Drafts > Archive), and replaces local sent echoes with the real IMAP record automatically.
- **Conversation Thread Stitching (	hreadStitchV1):** Stitches outgoing replies (in_reply_to, eferences, and normalized subjects) directly onto the parent conversation's 	hread_key and immediately refreshes the open thread after sending.
- **True Unified Sidebar Folders:** Clicking **Sent**, **Starred**, **Snoozed**, **Drafts**, **Archive**, **Spam**, or **Trash** while in Unified mode now shows **All Sent / All Starred / All Archive** across every connected account instead of switching to a single mailbox.
- **Streamlined Default Inbox Tab:** Combines **Primary + Updates + Payments** into a single **Default** tab (All | Default | Promos | Social) while keeping Gmail X-GM-RAW exact category sync active underneath.
## v3.0.0 (Release 3) - Native Rust + Tauri v2 Rewrite, Unified Calendar & Productivity Suite

### Highlights
- **100% Native Rust + Tauri v2 Backend:** Compiled ~9.4 MB standalone Windows executable running at ~33 MB RAM with native Windows WebView2 rendering and zero Electron/Node runtime overhead.
- **Zero-Cloud Encrypted Local Vault:** AES-256-GCM encryption with per-record AAD backed by a Win32 DPAPI (`CryptProtectData`) master key, optional scrypt startup PIN lock, and 1-click online encrypted backup (`VACUUM INTO`).
- **Gmail 5-Tab Exact Parity:** Default **Primary** tab alongside **Payments**, **Updates**, **Promos**, and **Social**, synced directly via Gmail IMAP `X-GM-RAW` plus smart local classification for Outlook, Zoho, and IMAP.
- **Full 2-Way Unified Calendar:** Month / Week / Day / Agenda views with Google Calendar REST v3, Microsoft Graph Calendar, Zoho CalDAV, RSVP actions, Email-to-Calendar scheduling, and `.ics` attachment import.
- **Custom Labels & Auto-Filter Rules:** Automatic IMAP/Gmail label import on sync, custom color-coded labels, and local auto-filter rules (`From / Domain / Subject` -> category, label, archive, mark read).
- **Productivity Pack:**
  - 1-Click Unsubscribe (RFC 8058 POST + browser/mailto fallback)
  - Follow-Up Radar (auto-resurface threads if no reply in 2d / 3d / 7d)
  - Slash Templates (`/snippets` expansion via `Tab`)
  - Encrypted Scheduled Send ("Send Later")
  - Windows System Tray (minimize-to-tray + 10-minute calendar meeting notifications)
  - Native WebView2 Zoom (`Ctrl +` / `Ctrl -` / `Ctrl 0`) & draggable column resizers
  - External links open cleanly in default OS browser via Rust `open::that`
- **Eye-Comfort Graphite Liquid Glass UI:** Reduced-glare Light and Dark themes, advanced searchable multi-account dropdown switcher for 10+ accounts, and always-visible Add Account button.

## v0.2.0 (Release 2)

- Graphite Liquid Glass UI adoption and performance improvements.

## v0.1.0 (Release 1)

- Initial release by Mian Hanzala.
