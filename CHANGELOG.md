# Changelog

All notable changes to UniversalMail are documented in this file.

## [0.1.0] — 2026-12-07 (First Public Release)

### Added
- **Multi-Account Gmail Workspace**: Manage multiple Gmail accounts in Chrome-style draggable tabs with per-account colors, unread badges, and a Unified Inbox with account, unread, starred, attachment, and date filters.
- **Google OAuth 2.0 (PKCE + Loopback)**: Native desktop OAuth using the system browser, `S256` PKCE, CSPRNG `state`, and Windows Credential Manager (DPAPI) token storage.
- **Encrypted Local Storage**: SQLCipher (AES-256) SQLite database with FTS5 full-text search and Gmail-style search operators (`from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:starred`, `in:`).
- **Adaptive Zero-Cost Sync**: Incremental Gmail History API (`messagesAdded`, `messagesDeleted`, `labelsAdded`, `labelsRemoved`) with `Fast`, `Balanced`, `Battery Saver`, and `Custom` profiles, `Retry-After` + exponential backoff, and live delta updates.
- **Full Email Workflow**: Compose, reply, reply-all, forward, RFC 2822/MIME sending with attachments, drafts, archive, star, important, snooze, spam, trash, permanent delete, custom labels, and contact autocomplete.
- **Security & Privacy**: Rust `ammonia` HTML sanitization, remote image blocking by default, safe attachment validation, and zero telemetry.
- **Windows Integration**: NSIS installer (`UniversalMail-Setup.exe`), portable ZIP (`UniversalMail-Portable.zip`), Desktop & Start Menu shortcuts, single-instance focus, and window state persistence.
