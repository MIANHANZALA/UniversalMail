# Changelog

## v2.0.0 - Native Rust + Tauri v2 Rewrite & Unified Productivity Suite

- **Core Architecture:** Rewrote backend in 100% native Rust (`rusqlite` FTS5, `imap`, `lettre`, `mail-parser`, `ammonia`, `aes-gcm`, `windows-sys` DPAPI) running at ~33 MB RAM.
- **Security Hardening:** AES-256-GCM local encryption with Win32 DPAPI-sealed master key, hard-pinned OAuth 2.0 + PKCE (`S256`), scrypt startup PIN lock, and zero hardcoded credentials.
- **Gmail-Grade Inbox:** 5 smart tabs (**Primary | Payments | Updates | Promos | Social**) powered by Gmail IMAP `X-GM-RAW` parity, custom color-coded labels (with automatic IMAP label import), and local auto-filter rules.
- **Full 2-Way Unified Calendar:** Google Calendar REST v3, Microsoft Graph Calendar, Zoho CalDAV, and 1-click `.ics` email invite import.
- **Productivity Pack:** 1-Click Unsubscribe, Follow-Up Radar, Slash Templates (`/snippets`), Scheduled Send, Windows System Tray with 10-minute meeting alerts, Native WebView2 Zoom, draggable pane resizers, and 1-click encrypted vault backup.
- **UI/UX:** Eye-comfort Graphite Liquid Glass theme (Light & Dark modes) with advanced multi-account switcher.

## v0.2.0

- Graphite Liquid Glass UI adoption and performance improvements.

## v0.1.0

- Initial release by Mian Hanzala.
