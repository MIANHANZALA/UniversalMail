-- UniversalMail Migration 0002: Persistent Snoozed Emails (UTC epoch ms)

CREATE TABLE IF NOT EXISTS snoozed_emails (
    email_id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL,
    wake_at_utc INTEGER NOT NULL,
    original_labels_json TEXT NOT NULL DEFAULT '[]',
    was_unread INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY (email_id) REFERENCES emails(id) ON DELETE CASCADE,
    FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_snoozed_wake_at ON snoozed_emails(wake_at_utc ASC);
CREATE INDEX IF NOT EXISTS idx_snoozed_account ON snoozed_emails(account_id, wake_at_utc ASC);
