-- UniversalMail Initial Database Schema (SQLCipher + FTS5)
-- Never store OAuth tokens or database keys in this database.

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY NOT NULL,
    email TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL,
    custom_label TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT '#4c8bf5',
    avatar_url TEXT,
    tab_order INTEGER NOT NULL DEFAULT 0,
    is_enabled INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'connected',
    last_error TEXT,
    sync_interval_secs INTEGER NOT NULL DEFAULT 120,
    unread_count INTEGER NOT NULL DEFAULT 0,
    total_messages INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS email_threads (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    gmail_thread_id TEXT NOT NULL,
    subject TEXT NOT NULL DEFAULT '',
    snippet TEXT NOT NULL DEFAULT '',
    message_count INTEGER NOT NULL DEFAULT 1,
    unread_count INTEGER NOT NULL DEFAULT 0,
    is_starred INTEGER NOT NULL DEFAULT 0,
    has_attachments INTEGER NOT NULL DEFAULT 0,
    last_message_at INTEGER NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    UNIQUE (account_id, gmail_thread_id)
);

CREATE TABLE IF NOT EXISTS emails (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    thread_id TEXT NOT NULL,
    gmail_message_id TEXT NOT NULL,
    gmail_thread_id TEXT NOT NULL,
    rfc_message_id TEXT,
    from_name TEXT NOT NULL DEFAULT '',
    from_email TEXT NOT NULL DEFAULT '',
    to_json TEXT NOT NULL DEFAULT '[]',
    cc_json TEXT NOT NULL DEFAULT '[]',
    bcc_json TEXT NOT NULL DEFAULT '[]',
    subject TEXT NOT NULL DEFAULT '',
    snippet TEXT NOT NULL DEFAULT '',
    body_text TEXT,
    body_html_sanitized TEXT,
    has_remote_images INTEGER NOT NULL DEFAULT 0,
    is_unread INTEGER NOT NULL DEFAULT 0,
    is_starred INTEGER NOT NULL DEFAULT 0,
    is_draft INTEGER NOT NULL DEFAULT 0,
    has_attachments INTEGER NOT NULL DEFAULT 0,
    internal_date INTEGER NOT NULL,
    size_estimate INTEGER NOT NULL DEFAULT 0,
    synced_at TEXT NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    FOREIGN KEY (thread_id) REFERENCES email_threads(id) ON DELETE CASCADE,
    UNIQUE (account_id, gmail_message_id)
);

CREATE TABLE IF NOT EXISTS labels (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    gmail_label_id TEXT NOT NULL,
    name TEXT NOT NULL,
    label_type TEXT NOT NULL DEFAULT 'user',
    color_bg TEXT,
    color_text TEXT,
    messages_unread INTEGER NOT NULL DEFAULT 0,
    messages_total INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    UNIQUE (account_id, gmail_label_id)
);

CREATE TABLE IF NOT EXISTS email_labels (
    email_id TEXT NOT NULL,
    label_id TEXT NOT NULL,
    PRIMARY KEY (email_id, label_id),
    FOREIGN KEY (email_id) REFERENCES emails(id) ON DELETE CASCADE,
    FOREIGN KEY (label_id) REFERENCES labels(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS attachments (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    email_id TEXT NOT NULL,
    gmail_attachment_id TEXT NOT NULL,
    filename TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    content_id TEXT,
    is_inline INTEGER NOT NULL DEFAULT 0,
    local_path TEXT,
    sha256 TEXT,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    FOREIGN KEY (email_id) REFERENCES emails(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS contacts (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    email TEXT NOT NULL,
    display_name TEXT NOT NULL DEFAULT '',
    interaction_count INTEGER NOT NULL DEFAULT 1,
    last_interacted_at INTEGER NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE,
    UNIQUE (account_id, email)
);

CREATE TABLE IF NOT EXISTS drafts (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    gmail_draft_id TEXT,
    reply_to_email_id TEXT,
    to_json TEXT NOT NULL DEFAULT '[]',
    cc_json TEXT NOT NULL DEFAULT '[]',
    bcc_json TEXT NOT NULL DEFAULT '[]',
    subject TEXT NOT NULL DEFAULT '',
    body_text TEXT NOT NULL DEFAULT '',
    body_html TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS synchronization_state (
    account_id TEXT PRIMARY KEY NOT NULL,
    last_history_id TEXT,
    initial_sync_complete INTEGER NOT NULL DEFAULT 0,
    next_page_token TEXT,
    last_sync_started_at TEXT,
    last_sync_completed_at TEXT,
    consecutive_failures INTEGER NOT NULL DEFAULT 0,
    next_retry_at INTEGER,
    is_paused INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
);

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

CREATE TABLE IF NOT EXISTS application_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS audit_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id TEXT,
    event_type TEXT NOT NULL,
    severity TEXT NOT NULL DEFAULT 'info',
    details_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

-- Performance indexes for 50-100+ accounts & Unified Inbox
CREATE INDEX IF NOT EXISTS idx_emails_account_date ON emails(account_id, internal_date DESC);
CREATE INDEX IF NOT EXISTS idx_emails_unified_date ON emails(internal_date DESC);
CREATE INDEX IF NOT EXISTS idx_emails_account_unread ON emails(account_id, is_unread, internal_date DESC);
CREATE INDEX IF NOT EXISTS idx_emails_starred ON emails(is_starred, internal_date DESC);
CREATE INDEX IF NOT EXISTS idx_email_labels_label ON email_labels(label_id, email_id);
CREATE INDEX IF NOT EXISTS idx_threads_account_date ON email_threads(account_id, last_message_at DESC);
CREATE INDEX IF NOT EXISTS idx_attachments_email ON attachments(email_id);
CREATE INDEX IF NOT EXISTS idx_audit_events_created ON audit_events(created_at DESC);
