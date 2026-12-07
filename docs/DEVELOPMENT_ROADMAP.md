# UniversalMail — Development Roadmap & Checklist

## Phase 0 — Architecture & Environment
- [x] Inspect workspace and existing files (`credentials/google-oauth.json` verified)
- [x] Audit development environment (Node v26.13.1, npm 11.20.0, WebView2 158.0.4370.61, Git 2.56.1; Rust + MSVC Build Tools identified as required prerequisite)
- [x] Verify SQLCipher + FTS5 + SQLx integration strategy
- [x] Create `.gitignore` protecting credentials and local databases
- [x] Author `ARCHITECTURE.md`, `SECURITY.md`, `DATABASE.md`, `GMAIL_API.md`, `DEVELOPMENT_ROADMAP.md`, `PERFORMANCE.md`, `DEVELOPMENT_STATUS.md`

## Phase 1 — Project Foundation
- [x] Initialize Tauri 2 + Svelte 5 + TypeScript + Vite + Tailwind CSS 4 project
- [x] Build modular Rust backend skeleton (`core`, `auth`, `accounts`, `gmail`, `sync`, `database`, `search`, `security`, `notifications`, `settings`)
- [x] Implement dark-first premium design system (deep charcoal surfaces, subtle borders, clean typography)
- [x] Implement main desktop layout: Top bar with dynamic account tabs, Left sidebar, Email list, Reading panel, Compose modal, Settings panel, OAuth configuration screen
- [x] Wire typed Tauri IPC commands with realistic mock dataset for initial UI verification
- [x] Configure Vitest frontend test suite and verify TypeScript + Vite build
- [ ] Compile & launch native Tauri 2 desktop binary (pending Rust + MSVC Build Tools installation on host)

## Phase 2 — Database & Security
- [ ] Enable SQLx + `libsqlite3-sys` (`bundled-sqlcipher`) + FTS5 migration execution
- [ ] Implement Windows Credential Manager master key storage & fail-closed `PRAGMA cipher_version` check
- [ ] Implement repository layer for all 12 tables
- [ ] Implement `ammonia` HTML sanitization & attachment security validator
- [ ] Write automated Rust tests verifying ciphertext on disk, FTS5 queries, and HTML XSS stripping

## Phase 3 — Google OAuth 2.0
- [ ] Wire `credentials/google-oauth.json` loader (no hardcoded credentials, no client secret)
- [ ] Implement PKCE `S256` + CSPRNG state + ephemeral loopback callback server (`127.0.0.1:0`)
- [ ] Implement token exchange, refresh, revocation, and Windows Credential Manager persistence
- [ ] Support adding/reconnecting/disconnecting multiple Gmail accounts
- [ ] Write unit tests for PKCE, state validation, token expiry, and account isolation

## Phase 4 — Gmail API Engine
- [ ] Implement Gmail REST API v1 client (`profile`, `labels`, `messages`, `threads`, `drafts`, `attachments`, `sending`)
- [ ] Implement recursive MIME parser & RFC 2822 message builder
- [ ] Implement read/unread, star/unstar, archive, trash/restore, and attachment download/upload
- [ ] Add mock HTTP server integration tests for Gmail API operations

## Phase 5 — Multi-Account Engine
- [ ] Dynamic account tab creation, reordering, renaming, custom colors, unread badges
- [ ] Isolated per-account state, navigation history, and error banners
- [ ] Bounded concurrency sync manager supporting 50–100+ accounts

## Phase 6 — Unified Inbox
- [ ] Cross-account unified timeline with originating account badges
- [ ] Filters: All accounts, Specific account, Unread, Starred, Has attachments, Date range
- [ ] Strict originating-account reply binding with mismatch protection

## Phase 7 — Synchronization Engine
- [ ] Initial resumable sync + Gmail History API incremental sync
- [ ] Exponential backoff with jitter, retry queue, network monitor, pause/resume/sync-now
- [ ] Native Windows notifications for new mail

## Phase 8 — Local Search Engine
- [ ] FTS5 incremental indexing off the UI thread
- [ ] Gmail-style operator parser (`from:`, `to:`, `subject:`, `after:`, `before:`, `has:attachment`, `is:unread`, `is:starred`)
- [ ] Global and per-account instant search

## Phase 9 — Advanced Features
- [ ] Email templates & multiple signatures
- [ ] Snooze & scheduled sending
- [ ] Rules/filters, bulk actions, keyboard shortcuts, offline queue

## Phase 10 — Security & Performance Audit
- [ ] `cargo audit`, `npm audit`, CSP & Tauri capability review
- [ ] Startup, account switch, memory, and 100-account concurrency benchmarks

## Phase 11 — Windows Release
- [ ] Application icons, version metadata, NSIS/WiX `UniversalMail-Setup.exe` bundle
- [ ] End-to-end verification of clean install and uninstall
