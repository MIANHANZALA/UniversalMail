# UniversalMail — Database Design

## 1. Engine & Encryption

- **Engine**: SQLite 3 via `sqlx` (`0.8`) linked against `libsqlite3-sys` with `bundled-sqlcipher`.
- **Encryption**: SQLCipher 4 (AES-256-CBC, PBKDF2-HMAC-SHA512, HMAC-SHA512 page authentication).
- **Full-Text Search**: SQLite **FTS5** virtual table (`search_index`) with `unicode61` tokenizer, kept in sync via transactional application indexing / triggers.
- **Location**: `%LOCALAPPDATA%\UniversalMail\data\universalmail.db` (WAL mode enabled for concurrent reads during background sync).
- **Key Management**: 256-bit key retrieved from Windows Credential Manager (`UniversalMail:db_master_key`) and supplied on every SQLx pool connection via `PRAGMA key = "x'<hex>'";` before any query executes.

---

## 2. Schema Overview (12 Core Tables)

### 1. `accounts`
Stores registered Gmail accounts (zero tokens stored here).
- `id` (TEXT PK, UUID v4)
- `email` (TEXT UNIQUE NOT NULL)
- `display_name` (TEXT NOT NULL)
- `custom_label` (TEXT NOT NULL — tab name, e.g., "Business Gmail")
- `color` (TEXT NOT NULL — hex accent color for tab & Unified Inbox badge)
- `avatar_url` (TEXT NULL)
- `tab_order` (INTEGER NOT NULL DEFAULT 0)
- `is_enabled` (INTEGER NOT NULL DEFAULT 1)
- `status` (TEXT NOT NULL — `connected`, `syncing`, `needs_reconnect`, `error`, `paused`)
- `last_error` (TEXT NULL)
- `sync_interval_secs` (INTEGER NOT NULL DEFAULT 120)
- `unread_count` (INTEGER NOT NULL DEFAULT 0)
- `total_messages` (INTEGER NOT NULL DEFAULT 0)
- `created_at` / `updated_at` (TEXT ISO-8601)

### 2. `email_threads`
Groups messages by Gmail `threadId` scoped to `account_id`.
- `id` (TEXT PK — `<account_id>:<gmail_thread_id>`)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `gmail_thread_id` (TEXT NOT NULL)
- `subject` (TEXT NOT NULL DEFAULT '')
- `snippet` (TEXT NOT NULL DEFAULT '')
- `message_count` (INTEGER NOT NULL DEFAULT 1)
- `unread_count` (INTEGER NOT NULL DEFAULT 0)
- `is_starred` (INTEGER NOT NULL DEFAULT 0)
- `has_attachments` (INTEGER NOT NULL DEFAULT 0)
- `last_message_at` (INTEGER NOT NULL — Unix ms for fast sorting)
- UNIQUE (`account_id`, `gmail_thread_id`)

### 3. `emails`
Stores individual Gmail messages without duplicating bodies across labels.
- `id` (TEXT PK — `<account_id>:<gmail_message_id>`)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `thread_id` (TEXT NOT NULL FK -> `email_threads.id` ON DELETE CASCADE)
- `gmail_message_id` (TEXT NOT NULL)
- `gmail_thread_id` (TEXT NOT NULL)
- `rfc_message_id` (TEXT NULL)
- `from_name` (TEXT NOT NULL DEFAULT '')
- `from_email` (TEXT NOT NULL DEFAULT '')
- `to_json` (TEXT NOT NULL DEFAULT '[]')
- `cc_json` (TEXT NOT NULL DEFAULT '[]')
- `bcc_json` (TEXT NOT NULL DEFAULT '[]')
- `subject` (TEXT NOT NULL DEFAULT '')
- `snippet` (TEXT NOT NULL DEFAULT '')
- `body_text` (TEXT NULL)
- `body_html_sanitized` (TEXT NULL)
- `has_remote_images` (INTEGER NOT NULL DEFAULT 0)
- `is_unread` (INTEGER NOT NULL DEFAULT 0)
- `is_starred` (INTEGER NOT NULL DEFAULT 0)
- `is_draft` (INTEGER NOT NULL DEFAULT 0)
- `has_attachments` (INTEGER NOT NULL DEFAULT 0)
- `internal_date` (INTEGER NOT NULL — Gmail internalDate ms)
- `size_estimate` (INTEGER NOT NULL DEFAULT 0)
- `synced_at` (TEXT NOT NULL)
- UNIQUE (`account_id`, `gmail_message_id`)

### 4. `labels`
Maps Gmail system (`INBOX`, `SENT`, `STARRED`, `DRAFT`, `SPAM`, `TRASH`) and user custom labels per account.
- `id` (TEXT PK — `<account_id>:<gmail_label_id>`)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `gmail_label_id` (TEXT NOT NULL)
- `name` (TEXT NOT NULL)
- `label_type` (TEXT NOT NULL — `system` | `user`)
- `color_bg` (TEXT NULL)
- `color_text` (TEXT NULL)
- `messages_unread` (INTEGER NOT NULL DEFAULT 0)
- `messages_total` (INTEGER NOT NULL DEFAULT 0)
- UNIQUE (`account_id`, `gmail_label_id`)

### 5. `email_labels`
Many-to-many junction between `emails` and `labels`.
- `email_id` (TEXT NOT NULL FK -> `emails.id` ON DELETE CASCADE)
- `label_id` (TEXT NOT NULL FK -> `labels.id` ON DELETE CASCADE)
- PRIMARY KEY (`email_id`, `label_id`)

### 6. `attachments`
Attachment metadata & safe local storage references.
- `id` (TEXT PK, UUID v4)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `email_id` (TEXT NOT NULL FK -> `emails.id` ON DELETE CASCADE)
- `gmail_attachment_id` (TEXT NOT NULL)
- `filename` (TEXT NOT NULL — sanitized display filename)
- `mime_type` (TEXT NOT NULL)
- `size_bytes` (INTEGER NOT NULL DEFAULT 0)
- `content_id` (TEXT NULL — for inline CID images)
- `is_inline` (INTEGER NOT NULL DEFAULT 0)
- `local_path` (TEXT NULL — relative safe path under attachments dir)
- `sha256` (TEXT NULL)

### 7. `contacts`
Auto-harvested and user-managed contacts for autocomplete.
- `id` (TEXT PK, UUID v4)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `email` (TEXT NOT NULL)
- `display_name` (TEXT NOT NULL DEFAULT '')
- `interaction_count` (INTEGER NOT NULL DEFAULT 1)
- `last_interacted_at` (INTEGER NOT NULL)
- UNIQUE (`account_id`, `email`)

### 8. `drafts`
Local & synced Gmail drafts.
- `id` (TEXT PK, UUID v4)
- `account_id` (TEXT NOT NULL FK -> `accounts.id` ON DELETE CASCADE)
- `gmail_draft_id` (TEXT NULL)
- `reply_to_email_id` (TEXT NULL)
- `to_json` / `cc_json` / `bcc_json` (TEXT NOT NULL DEFAULT '[]')
- `subject` (TEXT NOT NULL DEFAULT '')
- `body_text` (TEXT NOT NULL DEFAULT '')
- `body_html` (TEXT NOT NULL DEFAULT '')
- `updated_at` (TEXT NOT NULL)

### 9. `synchronization_state`
Per-account Gmail History API cursor & backoff state.
- `account_id` (TEXT PK FK -> `accounts.id` ON DELETE CASCADE)
- `last_history_id` (TEXT NULL)
- `initial_sync_complete` (INTEGER NOT NULL DEFAULT 0)
- `next_page_token` (TEXT NULL — for resumable initial sync)
- `last_sync_started_at` (TEXT NULL)
- `last_sync_completed_at` (TEXT NULL)
- `consecutive_failures` (INTEGER NOT NULL DEFAULT 0)
- `next_retry_at` (INTEGER NULL)
- `is_paused` (INTEGER NOT NULL DEFAULT 0)

### 10. `search_index` (FTS5 Virtual Table)
```sql
CREATE VIRTUAL TABLE IF NOT EXISTS search_index USING fts5(
    email_id UNINDEXED,
    account_id UNINDEXED,
    from_text,
    to_text,
    subject,
    body_text,
    attachment_names,
    tokenize = 'unicode61 remove_diacritics 2'
);
```

### 11. `application_settings`
Key-value JSON settings table (`key` TEXT PK, `value_json` TEXT NOT NULL, `updated_at` TEXT NOT NULL).

### 12. `audit_events`
Security and lifecycle audit trail (account added/removed, token refresh failure, encryption verified, attachment downloaded — never stores secrets or email content).
- `id` (INTEGER PK AUTOINCREMENT)
- `account_id` (TEXT NULL)
- `event_type` (TEXT NOT NULL)
- `severity` (TEXT NOT NULL — `info` | `warn` | `error`)
- `details_json` (TEXT NOT NULL DEFAULT '{}')
- `created_at` (TEXT NOT NULL)

---

## 3. Indexing & Pagination Strategy

- Composite indexes on `emails(account_id, internal_date DESC)`, `emails(internal_date DESC)` (for Unified Inbox), `emails(account_id, is_unread, internal_date DESC)`, `email_labels(label_id, email_id)`, and `email_threads(account_id, last_message_at DESC)`.
- Keyset pagination (`WHERE internal_date < ? ORDER BY internal_date DESC LIMIT 50`) for constant-time scrolling even with 100,000+ cached messages.
