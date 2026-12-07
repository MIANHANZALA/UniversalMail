# Changelog

All notable changes to UniversalMail are documented in this file.

## [0.2.0] — 2026-12-07 (Security Hardening & Feature Completion)

### Security
- **Strict OAuth Endpoint Validation**: `parse_oauth_file` now enforces exact Google endpoints (`https://accounts.google.com/o/oauth2/v2/auth` and `https://oauth2.googleapis.com/token`), rejecting lookalike hosts, HTTP, custom ports, userinfo, and invalid paths.
- **Safe Remote Image Blocking & Restore**: Sanitizes untrusted HTML while preserving valid `http(s)` image URLs in `data-remote-src`, keeping images blocked until per-message user consent and validating URL schemes before restoring.
- **Secure Attachment Handling**: Native Windows **Save As** dialog with filename & MIME validation; temporary internal attachment cache encrypted with AES-256-GCM (key in Windows Credential Manager) and cleaned on exit.

### Added & Fixed
- **Real Account Removal (`remove_account`)**: Stops sync workers, revokes Google OAuth tokens (best-effort), deletes Windows Credential Manager tokens, and atomically deletes all local account records from SQLCipher.
- **Persistent Settings & Snoozes**: `AppSettings` and `snoozed_emails` (migration `0002_snoozed_emails.sql`) now persist in SQLite across restarts, sleep/resume, and timezone changes using UTC timestamps.
- **FTS5 Search & Cursor Pagination**: Connected `search_index` FTS5 full-text & operator search (`from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:read`, `is:starred`, `after:`, `before:`, `label:`) with keyset cursor pagination (50 messages/page).
- **Complete Thread Rendering**: `ReadingPanel` now renders all messages in a conversation chronologically with expand/collapse, lazy body loading, per-message remote image consent, attachments, and quick reply actions.
- **Native Windows Desktop Notifications**: Real Windows notifications (`tauri-plugin-notification`) for newly synced emails showing sender & subject only.
- **Automated Release Pipeline**: GitHub Actions generates `SHA256SUMS.txt` and publishes tag releases automatically.

## [0.1.0] — 2026-12-07 (First Public Release)

### Added
- **Multi-Account Gmail Workspace**: Manage multiple Gmail accounts in Chrome-style draggable tabs with per-account colors, unread badges, and a Unified Inbox with account, unread, starred, attachment, and date filters.
- **Google OAuth 2.0 (PKCE + Loopback)**: Native desktop OAuth using the system browser, `S256` PKCE, CSPRNG `state`, and Windows Credential Manager (DPAPI) token storage.
- **Encrypted Local Storage**: SQLCipher (AES-256) SQLite database with FTS5 full-text search and Gmail-style search operators (`from:`, `to:`, `subject:`, `has:attachment`, `is:unread`, `is:starred`, `in:`).
- **Adaptive Zero-Cost Sync**: Incremental Gmail History API (`messagesAdded`, `messagesDeleted`, `labelsAdded`, `labelsRemoved`) with `Fast`, `Balanced`, `Battery Saver`, and `Custom` profiles, `Retry-After` + exponential backoff, and live delta updates.
- **Full Email Workflow**: Compose, reply, reply-all, forward, RFC 2822/MIME sending with attachments, drafts, archive, star, important, snooze, spam, trash, permanent delete, custom labels, and contact autocomplete.
- **Security & Privacy**: Rust `ammonia` HTML sanitization, remote image blocking by default, safe attachment validation, and zero telemetry.
- **Windows Integration**: NSIS installer (`UniversalMail-Setup.exe`), portable ZIP (`UniversalMail-Portable.zip`), Desktop & Start Menu shortcuts, single-instance focus, and window state persistence.
