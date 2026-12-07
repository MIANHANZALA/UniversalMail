# Privacy Policy (Local-First Architecture)

UniversalMail is a local-first Windows desktop application with **no backend server, no telemetry, and no analytics**.

## What Stays on Your Computer

All application state remains on your Windows user profile:

- **Encrypted Email Database**: `%LOCALAPPDATA%\UniversalMail\data\universalmail.db` — encrypted with SQLCipher (AES-256). Contains synced email metadata, sanitized message bodies, labels, contacts, persisted settings, snoozed email schedules, and FTS5 search indexes.
- **OAuth Tokens & Encryption Keys**: Stored in **Windows Credential Manager** (protected by Windows DPAPI tied to your Windows logon) — including the SQLCipher master key and AES-256-GCM attachment cache key.
- **Attachments**: Saved directly to the destination you choose via the Windows **Save As** dialog; any temporary internal cache is encrypted with AES-256-GCM and purged on exit.
- **OAuth Client Configuration**: Read from `%LOCALAPPDATA%\UniversalMail\config\google-oauth.json` (or `credentials/google-oauth.json` in development).
- **UI Preferences**: Theme and custom account tab order are stored in WebView2 `localStorage`.

## What Is Transmitted Over the Network

UniversalMail communicates **exclusively** with official Google endpoints:

1. **Google OAuth 2.0** (`accounts.google.com`, `oauth2.googleapis.com`): Used only when you connect/reconnect a Gmail account, refresh an expired access token, or revoke tokens.
2. **Gmail REST API v1** (`gmail.googleapis.com`): Used to sync your emails, labels, drafts, attachments, and send messages using the `https://www.googleapis.com/auth/gmail.modify` scope.

No email content, metadata, usage metrics, crash reports, or credentials are ever sent to UniversalMail maintainers or any third-party cloud service.

## Remote Images

External images inside HTML emails are **blocked by default** so senders cannot use tracking pixels to log your IP address or read timestamps without your consent.
