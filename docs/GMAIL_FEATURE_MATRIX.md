# UniversalMail — Gmail Feature Audit Matrix & Sync Architecture Decision

## 1. Gmail Feature Audit Matrix

| Category | Feature | Gmail API Endpoint / Operation | Pre-Upgrade Status | Backend Implementation | Frontend Implementation | Automated Tests |
|---|---|---|---|---|---|---|
| **Mailboxes** | Unified Inbox, Account Inbox, All Mail, Sent, Drafts, Starred, Archive, Spam, Trash | `messages.list` + label filtering (`INBOX`, `SENT`, `DRAFT`, `STARRED`, `SPAM`, `TRASH`) | Partial (sync read-only) | `gmail/messages.rs` + `EmailRepository` | `Sidebar.svelte` + `mailStore` | `workers.rs`, `mailStore.test.ts` |
| **Mailboxes** | Important, Snoozed, Categories (`Primary`, `Social`, `Promotions`, `Updates`, `Forums`), User Labels | `GET /labels`, `CATEGORY_*`, `IMPORTANT` | Missing | `gmail/labels.rs` + label sync | `Sidebar.svelte` categories & user labels | `messages.rs`, `labels.rs` |
| **Operations** | Send Email, Reply, Reply All, Forward | `POST /messages/send` (RFC 2822 + MIME) | Missing | `gmail/sending.rs` (`build_raw_mime_message` + `send_message`) | `ComposeModal.svelte` wired to `send_email` | `sending.rs` MIME test |
| **Operations** | Drafts (Create, Autosave, Edit, Delete, Send) | `POST /drafts`, `PUT /drafts/{id}`, `DELETE /drafts/{id}`, `POST /drafts/send` | Missing | `gmail/drafts.rs` | `ComposeModal.svelte` autosave + discard | `drafts.rs` |
| **Operations** | Read/Unread, Star/Unstar, Important, Archive, Spam/Not Spam, Labels | `POST /messages/{id}/modify` | UI-only | `gmail/messages.rs` (`modify_message`) + `modify_email_labels` | `ReadingPanel.svelte` + `mailStore` | `messages.rs` mock HTTP |
| **Operations** | Move to Trash / Restore from Trash | `POST /messages/{id}/trash`, `/untrash` | UI-only | `gmail/messages.rs` (`trash_message`, `untrash_message`) | `ReadingPanel.svelte` + `EmailList.svelte` | `messages.rs` mock HTTP |
| **Operations** | Permanent Delete | `DELETE /messages/{id}` (note: requires `https://mail.google.com/` scope if outside Trash; `gmail.modify` returns 403 and is handled cleanly) | Missing | `gmail/messages.rs` (`delete_message_permanently`) | `ReadingPanel.svelte` confirmation | `messages.rs` |
| **Operations** | Bulk Selection & Bulk Actions | `POST /messages/batchModify` | Missing | `gmail/messages.rs` (`batch_modify_messages`) | `EmailList.svelte` multi-select toolbar | `mailStore.test.ts` |
| **Compose** | To/CC/BCC, Attachments, Contact Autocomplete, Signature | `POST /messages/send` + SQLite `contacts` | Partial | `sending.rs` + `list_contacts` | `ComposeModal.svelte` + `SettingsView.svelte` | `sending.rs` |
| **Reading** | MIME Parsing, HTML/Text, Threading, Attachment Download, Remote Image Block | `GET /messages/{id}?format=full`, `/attachments/{attId}` | Partial | `messages.rs` + `attachments.rs` + `ammonia` | `ReadingPanel.svelte` thread view + download | `html_sanitization.rs` |
| **Search** | `from:`, `to:`, `subject:`, `has:attachment`, `filename:`, `is:unread/read/starred/important`, `after/before`, `newer_than/older_than`, `label:`, `in:`, `larger/smaller:` | Local FTS5 + SQLite query | Partial | `search/query.rs` | `format.ts` + `SearchBar.svelte` | `query.rs`, `format.test.ts` |
| **Sync** | Near-Instant Incremental Sync | `GET /history` + `GET /profile` | 120s stub | Adaptive `5s`–`10s` History API daemon + `SyncScheduler` dedup | Live Tauri event listeners (`new-mail`, `account-updated`) | `workers.rs`, `scheduler.rs` |

---

## 2. Push (`users.watch` + Pub/Sub) vs. Local Adaptive Polling Decision

| Dimension | Option A: Gmail Push (`users.watch` + Pub/Sub + HTTPS Relay) | Option B: Local Adaptive History API Polling (Selected) |
|---|---|---|
| **Infrastructure** | Requires a permanently reachable public HTTPS webhook server + Google Cloud Pub/Sub topic & subscription | **Zero external hosting** — runs 100% locally on the user's Windows PC |
| **Security & Privacy** | Public endpoint must authenticate Pub/Sub JWTs and relay account metadata; increases attack surface | **Zero external relay** — all OAuth tokens and Gmail traffic stay strictly between user's PC and `googleapis.com` |
| **Delivery Latency** | ~1–3 seconds | **~5 seconds** (active account) / **~10 seconds** (background accounts) |
| **Quota Cost** | `watch` (100 units/week/account) + `history.list` (2 units/event) | `history.list` = **2 quota units/poll**. At 5s active + 10s background for 10 accounts: ~2.2 units/sec total vs **250 units/sec/user** & **1,000,000,000 units/day/project** limit (<1% of quota) |
| **Reliability** | Requires watch renewal every 7 days + missed-notification reconciliation | Self-healing on every poll; `404` expired `historyId` falls back to paginated `messages.list`; transient network errors mark `Offline` without losing cached mail |

**Decision**: **Option B (Local Adaptive History API Polling)** is the optimal architecture for a privacy-focused, zero-hosting Windows desktop application. If a user later deploys an optional self-hosted relay, the `SyncScheduler` + `sync_account` pipeline is already decoupled to accept push triggers.
