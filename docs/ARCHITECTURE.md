# UniversalMail — System Architecture

## 1. Overview

**UniversalMail** is a local-first, Gmail-only Windows desktop email management platform engineered with **Tauri 2**, **Rust**, **Svelte 5**, **TypeScript**, **Tailwind CSS 4**, and **SQLite + SQLCipher + FTS5 (via SQLx)**.

It is architected to manage **50–100+ Gmail accounts** concurrently from a single lightweight desktop application without any mandatory cloud backend, VPS, or subscription service.

### Architectural Principles
1. **Gmail-Only Specialization**: Exclusively targets Google's official Gmail REST API v1. No IMAP, SMTP, POP3, or generic multi-provider abstractions.
2. **Rust-First Security Boundary**: All OAuth flows, token storage, Gmail API calls, MIME parsing, HTML sanitization, attachment validation, and encrypted database access happen exclusively inside the Rust backend. The Svelte 5 frontend never receives OAuth access tokens, refresh tokens, or database encryption keys.
3. **Isolated Account Domains**: Every connected Gmail account has isolated Windows Credential Manager entries, isolated synchronization state (`history_id`, backoff, rate-limit tokens), and independent error recovery. One account's token expiry or quota limit never impacts other accounts.
4. **Local-First Performance**: Aggressive local caching in encrypted SQLite + FTS5 enables sub-200ms cached account switching, offline reading, and instant full-text search across all accounts.
5. **Bounded Concurrency**: Synchronization uses a bounded worker pool (`tokio::sync::Semaphore`), per-account token buckets, and priority queuing (active tab > recently viewed > background poll) to scale cleanly to 100+ accounts within Google API quotas.

---

## 2. High-Level Component Diagram

```
+-------------------------------------------------------------------------+
|                    Svelte 5 + TypeScript + Tailwind 4                   |
|  [Top Bar / Dynamic Account Tabs] [Sidebar] [Email List] [Reading Pane] |
|  [Unified Inbox] [Search Bar] [Compose Modal] [Settings & OAuth Setup]  |
+------------------------------------+------------------------------------+
                                     | Tauri IPC (Typed invoke + Events)
                                     | Strict CSP, Minimal Capabilities
+------------------------------------v------------------------------------+
|                         Rust Backend (Tauri 2)                          |
|                                                                         |
|  +------------------+  +-------------------+  +----------------------+  |
|  |   Core Engine    |  |   Auth Engine     |  |  Account Manager     |  |
|  | - AppState       |  | - OAuth 2.0 PKCE  |  | - Account Registry   |  |
|  | - Configuration  |  | - Loopback Server |  | - Isolated State     |  |
|  | - Typed Errors   |  | - Token Manager   |  | - Unread Counters    |  |
|  | - Event Bus      |  | - Win Cred Mgr    |  | - Status Tracking    |  |
|  +------------------+  +-------------------+  +----------------------+  |
|                                                                         |
|  +------------------+  +-------------------+  +----------------------+  |
|  |  Gmail API Eng.  |  |   Sync Engine     |  |   Security Engine    |  |
|  | - Reqwest Client |  | - Scheduler       |  | - SQLCipher Key Mgr  |  |
|  | - Profile/Labels |  | - Bounded Workers |  | - HTML Sanitization  |  |
|  | - Messages/MIME  |  | - History API     |  | - Attachment Guard   |  |
|  | - Threads/Drafts |  | - Exponential     |  | - Audit Logging      |  |
|  | - Sending        |  |   Backoff & Retry |  |                      |  |
|  +------------------+  +-------------------+  +----------------------+  |
|                                                                         |
|  +-------------------------------------------------------------------+  |
|  |        Database & Search Engine (SQLx + SQLCipher + FTS5)         |  |
|  | - Encrypted SQLite DB  - Repositories  - Incremental FTS5 Index   |  |
|  +-------------------------------------------------------------------+  |
+------------------------------------+------------------------------------+
                                     |
        +----------------------------+----------------------------+
        v                            v                            v
[Windows Credential Mgr]     [Encrypted Local Storage]    [Google Gmail API v1]
(OAuth Tokens & DB Key)      (%LOCALAPPDATA%\UniversalMail) (HTTPS / TLS 1.3)
```

---

## 3. Directory Structure

### Backend (`src-tauri/src/`)
| Module | Responsibility |
|---|---|
| `main.rs` / `lib.rs` | Tauri 2 application bootstrap, plugin registration, IPC command registration, graceful shutdown |
| `core/` | `AppState`, runtime configuration (`google-oauth.json` loader), unified `AppError` enum, Tauri event emitters |
| `auth/` | PKCE (`S256`), CSPRNG state, ephemeral loopback HTTP callback server (`127.0.0.1:0`), token exchange/refresh/revocation, Windows Credential Manager store |
| `accounts/` | Multi-account lifecycle (add, remove, reconnect, rename, color, sync status, unread counts, isolated state map) |
| `gmail/` | Typed Gmail REST API v1 client, profile, messages, threads, labels, drafts, attachments, RFC 2822 + MIME parsing/building, sending |
| `sync/` | Priority scheduler, bounded worker pool, Gmail History API incremental sync, exponential backoff with jitter, network connectivity monitor |
| `database/` | SQLx pool initialization with SQLCipher `PRAGMA key`, migration runner, typed domain models, repository layer |
| `search/` | Gmail-style query parser (`from:`, `to:`, `subject:`, `after:`, `before:`, `has:attachment`, `is:unread`, `is:starred`), FTS5 query compiler, incremental indexer |
| `security/` | DPAPI/Credential Manager key derivation, `ammonia` HTML sanitizer, attachment filename/MIME/size/path-traversal validator |
| `notifications/` | Native Windows toast notification dispatcher with per-account mute/filter rules |
| `settings/` | Persisted user preferences (sync interval, remote images policy, theme, shortcuts, concurrency limits) |

### Frontend (`src/`)
| Directory | Responsibility |
|---|---|
| `lib/types/` | Strict TypeScript interfaces mirroring Rust IPC DTOs (zero sensitive token fields) |
| `lib/stores/` | Svelte 5 reactive state (`$state` / `$derived`) for accounts, active tab, unified inbox, messages, search, settings, compose |
| `lib/services/` | Thin IPC bridge wrapping `@tauri-apps/api/core` `invoke` with mock fallback only during standalone browser preview |
| `lib/utils/` | Date formatting, avatar initials, keyboard shortcut manager, search operator helpers |
| `components/` | Modular UI: `navigation/`, `tabs/`, `sidebar/`, `inbox/`, `email/`, `compose/`, `search/`, `settings/`, `account/` |

---

## 4. Platform Requirements & SQLCipher Strategy

- **Target OS**: Windows 10 / Windows 11 (x64) with Microsoft Edge WebView2 Runtime.
- **Google OAuth Config**: User-supplied Desktop OAuth JSON (`credentials/google-oauth.json` or `%LOCALAPPDATA%\UniversalMail\config\google-oauth.json`) using `http://localhost` loopback redirect and PKCE (`S256`). See `credentials/google-oauth.example.json` for the expected schema.
- **Build Toolchain**: Node.js 20+, Rust 1.80+, Visual Studio C++ Build Tools (MSVC + Windows SDK), and OpenSSL Win64 for `libsqlite3-sys` (`bundled-sqlcipher`).
- **SQLCipher + FTS5 + SQLx Strategy**:
  - Uses `sqlx = { version = "0.8", default-features = false, features = ["runtime-tokio-rustls", "sqlite", "migrate", "macros", "chrono", "uuid"] }`.
  - Paired with `libsqlite3-sys = { version = "0.30", features = ["bundled-sqlcipher"] }`.
  - Executes `PRAGMA key = "x'<64-hex-key>'";` on every connection via `SqliteConnectOptions`, followed by runtime verification of `PRAGMA cipher_version;` and `CREATE VIRTUAL TABLE ... USING fts5(...)` in automated integration tests.
  - Fails closed: if `PRAGMA cipher_version` returns empty, startup aborts rather than falling back to unencrypted SQLite.
