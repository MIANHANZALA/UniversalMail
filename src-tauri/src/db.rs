use crate::dpapi::{
    decrypt_data, decrypt_from_base64, encrypt_data, encrypt_to_base64, ensure_vault_directories,
    init_master_key,
};
use crate::sanitizer::activate_remote_images;
use chrono::Datelike;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub sync_profile: String,
    pub undo_send_secs: i64,
    pub block_remote_images: bool,
    pub desktop_notifications: bool,
    pub compact_density: bool,
    pub signature: String,
    pub has_pin: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "light".to_string(),
            sync_profile: "fast".to_string(),
            undo_send_secs: 5,
            block_remote_images: false,
            desktop_notifications: true,
            compact_density: false,
            signature: String::new(),
            has_pin: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: String,
    pub provider: String,
    pub email: String,
    pub display_name: String,
    pub custom_label: String,
    pub color: String,
    pub auth_mode: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub imap_secure: bool,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_secure: bool,
    pub signature: String,
    pub tab_order: i64,
    pub status: String,
    pub last_error: Option<String>,
    pub last_synced_at: Option<i64>,
    pub is_demo: bool,
    pub unread_count: i64,
    pub total_messages: i64,
}

#[derive(Debug, Clone)]
pub struct AccountFull {
    pub summary: AccountSummary,
    pub credentials: serde_json::Value,
}

#[derive(Debug, Clone)]
pub struct UpsertAccountInput {
    pub id: Option<String>,
    pub provider: String,
    pub email: String,
    pub display_name: String,
    pub custom_label: String,
    pub color: String,
    pub auth_mode: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub imap_secure: bool,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_secure: bool,
    pub credentials: serde_json::Value,
    pub signature: String,
    pub status: String,
    pub last_error: Option<String>,
    pub last_synced_at: Option<i64>,
    pub is_demo: bool,
}

#[derive(Debug, Clone)]
pub struct AttachmentInput {
    pub id: Option<String>,
    pub filename: String,
    pub mime_type: String,
    pub content_id: Option<String>,
    pub is_inline: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct MessageInput {
    pub id: Option<String>,
    pub remote_uid: i64,
    pub remote_path: String,
    pub folder: String,
    pub thread_key: Option<String>,
    pub rfc_message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references_list: Vec<String>,
    pub from_name: String,
    pub from_email: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub snippet: String,
    pub body_text: String,
    pub body_html_sanitized: String,
    pub has_remote_images: bool,
    pub is_unread: bool,
    pub is_starred: bool,
    pub snoozed_until: Option<i64>,
    pub internal_date: i64,
    pub size_bytes: i64,
    pub is_demo: bool,
    pub attachments: Vec<AttachmentInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRow {
    pub id: String,
    pub account_id: String,
    pub account_label: String,
    pub account_email: String,
    pub account_color: String,
    pub provider: String,
    pub folder: String,
    pub thread_key: String,
    pub from_name: String,
    pub from_email: String,
    pub subject: String,
    pub snippet: String,
    pub has_remote_images: bool,
    pub has_attachments: bool,
    pub is_unread: bool,
    pub is_starred: bool,
    pub snoozed_until: Option<i64>,
    pub internal_date: i64,
    pub thread_count: i64,
    pub category: String,
    pub is_vip: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageListResponse {
    pub items: Vec<MessageRow>,
    pub total_count: i64,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentMeta {
    pub id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub is_inline: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadMessage {
    pub id: String,
    pub account_id: String,
    pub account_label: String,
    pub account_email: String,
    pub account_color: String,
    pub provider: String,
    pub folder: String,
    pub thread_key: String,
    pub rfc_message_id: Option<String>,
    pub from_name: String,
    pub from_email: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub subject: String,
    pub snippet: String,
    pub body_text: String,
    pub body_html: String,
    pub has_remote_images: bool,
    pub images_loaded: bool,
    pub has_attachments: bool,
    pub is_unread: bool,
    pub is_starred: bool,
    pub internal_date: i64,
    pub attachments: Vec<AttachmentMeta>,
    pub category: String,
    pub is_vip: bool,
    pub unsubscribe_url: String,
    pub unsubscribe_mailto: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCount {
    pub provider: String,
    pub total: i64,
    pub unread: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayActivity {
    pub label: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStats {
    pub total_messages: i64,
    pub total_unread: i64,
    pub snoozed_count: i64,
    pub by_provider: Vec<ProviderCount>,
    pub folder_counts: HashMap<String, i64>,
    pub daily_activity: Vec<DayActivity>,
    pub has_demo: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOAuthStatus {
    pub configured: bool,
    pub client_id_preview: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedOAuthProviders {
    pub google: SavedOAuthStatus,
    pub outlook: SavedOAuthStatus,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactItem {
    pub email: String,
    pub display_name: String,
    pub interaction_count: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryMessagesParams {
    pub view_mode: Option<String>,
    pub account_id: Option<String>,
    pub folder: Option<String>,
    pub unread: Option<String>,
    pub starred: Option<String>,
    pub attachments: Option<String>,
    pub date_range: Option<String>,
    pub provider: Option<String>,
    pub category: Option<String>,
    pub label_id: Option<String>,
    pub q: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

pub fn normalize_thread_key(
    account_id: &str,
    subject: &str,
    rfc_message_id: Option<&str>,
    in_reply_to: Option<&str>,
    references_list: &[String],
) -> String {
    if let Some(first_ref) = references_list.first() {
        if !first_ref.is_empty() {
            return format!("{account_id}:ref:{first_ref}");
        }
    }
    if let Some(reply) = in_reply_to {
        if !reply.is_empty() {
            return format!("{account_id}:ref:{reply}");
        }
    }
    let mut clean = subject.trim().to_string();
    loop {
        let lower = clean.to_lowercase();
        if lower.starts_with("re:") {
            clean = clean[3..].trim().to_string();
        } else if lower.starts_with("fwd:") {
            clean = clean[4..].trim().to_string();
        } else if lower.starts_with("fw:") {
            clean = clean[3..].trim().to_string();
        } else {
            break;
        }
    }
    let lower_clean = clean.to_lowercase();
    if !lower_clean.is_empty() {
        let hash = hex::encode(Sha1::digest(lower_clean.as_bytes()));
        return format!("{account_id}:subj:{}", &hash[..16]);
    }
    let fallback = rfc_message_id
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    format!("{account_id}:msg:{fallback}")
}

struct ParsedSearch {
    free_text: Vec<String>,
    from: Option<String>,
    to: Option<String>,
    subject: Option<String>,
    in_folder: Option<String>,
    provider: Option<String>,
    has_attachment: bool,
    is_unread: bool,
    is_starred: bool,
}

fn parse_search_operators(raw: &str) -> ParsedSearch {
    let mut out = ParsedSearch {
        free_text: Vec::new(),
        from: None,
        to: None,
        subject: None,
        in_folder: None,
        provider: None,
        has_attachment: false,
        is_unread: false,
        is_starred: false,
    };
    for token in raw.split_whitespace() {
        let lower = token.to_lowercase();
        if let Some(v) = lower.strip_prefix("from:") {
            out.from = Some(v.to_string());
        } else if let Some(v) = lower.strip_prefix("to:") {
            out.to = Some(v.to_string());
        } else if let Some(v) = lower.strip_prefix("subject:") {
            out.subject = Some(v.to_string());
        } else if let Some(v) = lower.strip_prefix("in:") {
            out.in_folder = Some(v.to_string());
        } else if let Some(v) = lower.strip_prefix("provider:") {
            out.provider = Some(v.to_string());
        } else if lower == "has:attachment" {
            out.has_attachment = true;
        } else if lower == "is:unread" {
            out.is_unread = true;
        } else if lower == "is:starred" {
            out.is_starred = true;
        } else {
            out.free_text.push(token.to_string());
        }
    }
    out
}

fn build_fts_match_query(tokens: &[String]) -> String {
    tokens
        .iter()
        .map(|t| {
            t.chars()
                .filter(|c| !matches!(c, '"' | '\'' | '*' | '^' | '(' | ')' | '{' | '}' | '[' | ']' | ':'))
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub struct VaultDb {
    conn: Mutex<Connection>,
    master_key: [u8; 32],
}

impl VaultDb {
    pub fn open(custom_root: Option<&Path>, db_path_override: Option<&Path>) -> Result<Self, String> {
        let master_key = init_master_key(custom_root)?;
        let resolved_path = if let Some(p) = db_path_override {
            p.to_path_buf()
        } else {
            let (_, _, data_dir, _) = ensure_vault_directories(custom_root)?;
            data_dir.join("UniversalMail.sqlite")
        };

        let conn = Connection::open(resolved_path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            PRAGMA cache_size = -8000;

            CREATE TABLE IF NOT EXISTS accounts (
              id TEXT PRIMARY KEY,
              provider TEXT NOT NULL,
              email TEXT NOT NULL,
              display_name TEXT NOT NULL,
              custom_label TEXT NOT NULL,
              color TEXT NOT NULL,
              auth_mode TEXT NOT NULL,
              imap_host TEXT NOT NULL,
              imap_port INTEGER NOT NULL,
              imap_secure INTEGER NOT NULL DEFAULT 1,
              smtp_host TEXT NOT NULL,
              smtp_port INTEGER NOT NULL,
              smtp_secure INTEGER NOT NULL DEFAULT 1,
              credentials_enc TEXT NOT NULL,
              signature TEXT NOT NULL DEFAULT '',
              tab_order INTEGER NOT NULL DEFAULT 0,
              status TEXT NOT NULL DEFAULT 'connected',
              last_error TEXT,
              last_synced_at INTEGER,
              is_demo INTEGER NOT NULL DEFAULT 0,
              created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS folder_cursors (
              account_id TEXT NOT NULL,
              folder TEXT NOT NULL,
              remote_path TEXT NOT NULL,
              uid_validity INTEGER NOT NULL DEFAULT 0,
              last_uid INTEGER NOT NULL DEFAULT 0,
              PRIMARY KEY (account_id, folder),
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS messages (
              id TEXT PRIMARY KEY,
              account_id TEXT NOT NULL,
              remote_uid INTEGER NOT NULL DEFAULT 0,
              remote_path TEXT NOT NULL DEFAULT 'INBOX',
              folder TEXT NOT NULL DEFAULT 'inbox',
              thread_key TEXT NOT NULL,
              rfc_message_id TEXT,
              in_reply_to TEXT,
              references_json TEXT NOT NULL DEFAULT '[]',
              from_name TEXT NOT NULL,
              from_email TEXT NOT NULL,
              to_json TEXT NOT NULL DEFAULT '[]',
              cc_json TEXT NOT NULL DEFAULT '[]',
              subject TEXT NOT NULL,
              snippet TEXT NOT NULL,
              body_text_enc TEXT NOT NULL,
              body_html_enc TEXT NOT NULL,
              has_remote_images INTEGER NOT NULL DEFAULT 0,
              has_attachments INTEGER NOT NULL DEFAULT 0,
              is_unread INTEGER NOT NULL DEFAULT 1,
              is_starred INTEGER NOT NULL DEFAULT 0,
              snoozed_until INTEGER,
              internal_date INTEGER NOT NULL,
              size_bytes INTEGER NOT NULL DEFAULT 0,
              is_demo INTEGER NOT NULL DEFAULT 0,
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_messages_folder_date ON messages(folder, internal_date DESC);
            CREATE INDEX IF NOT EXISTS idx_messages_acc_folder_date ON messages(account_id, folder, internal_date DESC);
            CREATE INDEX IF NOT EXISTS idx_messages_thread ON messages(thread_key, internal_date ASC);
            CREATE INDEX IF NOT EXISTS idx_messages_snooze ON messages(snoozed_until);
            CREATE UNIQUE INDEX IF NOT EXISTS idx_messages_remote ON messages(account_id, remote_path, remote_uid) WHERE remote_uid > 0;

            CREATE TABLE IF NOT EXISTS attachments (
              id TEXT PRIMARY KEY,
              message_id TEXT NOT NULL,
              account_id TEXT NOT NULL,
              filename TEXT NOT NULL,
              mime_type TEXT NOT NULL,
              size_bytes INTEGER NOT NULL,
              content_id TEXT,
              is_inline INTEGER NOT NULL DEFAULT 0,
              sha256 TEXT NOT NULL,
              data_enc BLOB NOT NULL,
              FOREIGN KEY (message_id) REFERENCES messages(id) ON DELETE CASCADE,
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

            CREATE INDEX IF NOT EXISTS idx_attachments_msg ON attachments(message_id);

            CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
              message_id UNINDEXED,
              account_id UNINDEXED,
              from_text,
              to_text,
              subject,
              body_text,
              attachment_names
            );

            CREATE TABLE IF NOT EXISTS settings (
              key TEXT PRIMARY KEY,
              value_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trusted_senders (
              email TEXT PRIMARY KEY,
              trusted_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS contacts (
              email TEXT PRIMARY KEY,
              display_name TEXT NOT NULL,
              interaction_count INTEGER NOT NULL DEFAULT 1,
              last_seen_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS oauth_clients (
              provider TEXT PRIMARY KEY,
              config_enc TEXT NOT NULL,
              updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS calendar_events (
              id TEXT PRIMARY KEY,
              account_id TEXT NOT NULL,
              remote_id TEXT NOT NULL,
              calendar_id TEXT NOT NULL DEFAULT 'primary',
              title TEXT NOT NULL,
              description_enc TEXT NOT NULL,
              location TEXT NOT NULL DEFAULT '',
              start_ms INTEGER NOT NULL,
              end_ms INTEGER NOT NULL,
              all_day INTEGER NOT NULL DEFAULT 0,
              status TEXT NOT NULL DEFAULT 'confirmed',
              response_status TEXT NOT NULL DEFAULT 'accepted',
              attendees_json TEXT NOT NULL DEFAULT '[]',
              meeting_url TEXT NOT NULL DEFAULT '',
              etag TEXT NOT NULL DEFAULT '',
              raw_href TEXT NOT NULL DEFAULT '',
              is_demo INTEGER NOT NULL DEFAULT 0,
              updated_at INTEGER NOT NULL,
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );

            CREATE UNIQUE INDEX IF NOT EXISTS idx_cal_acc_remote ON calendar_events(account_id, remote_id);
            CREATE INDEX IF NOT EXISTS idx_cal_range ON calendar_events(start_ms, end_ms);

            CREATE TABLE IF NOT EXISTS vip_senders (
              email TEXT PRIMARY KEY,
              created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS follow_ups (
              id TEXT PRIMARY KEY,
              account_id TEXT NOT NULL,
              thread_key TEXT NOT NULL,
              subject TEXT NOT NULL,
              recipient TEXT NOT NULL,
              remind_at INTEGER NOT NULL,
              status TEXT NOT NULL DEFAULT 'pending',
              created_at INTEGER NOT NULL,
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_follow_ups_due ON follow_ups(status, remind_at);

            CREATE TABLE IF NOT EXISTS snippets (
              id TEXT PRIMARY KEY,
              shortcut TEXT NOT NULL UNIQUE,
              title TEXT NOT NULL,
              body TEXT NOT NULL,
              updated_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS scheduled_sends (
              id TEXT PRIMARY KEY,
              account_id TEXT NOT NULL,
              payload_enc TEXT NOT NULL,
              send_at INTEGER NOT NULL,
              to_preview TEXT NOT NULL,
              subject TEXT NOT NULL,
              status TEXT NOT NULL DEFAULT 'pending',
              last_error TEXT,
              created_at INTEGER NOT NULL,
              FOREIGN KEY (account_id) REFERENCES accounts(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_sched_due ON scheduled_sends(status, send_at);

            CREATE TABLE IF NOT EXISTS labels (
              id TEXT PRIMARY KEY,
              name TEXT NOT NULL UNIQUE,
              color TEXT NOT NULL DEFAULT '#CFA867',
              created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS message_labels (
              message_id TEXT NOT NULL,
              label_id TEXT NOT NULL,
              PRIMARY KEY (message_id, label_id),
              FOREIGN KEY (message_id) REFERENCES messages(id) ON DELETE CASCADE,
              FOREIGN KEY (label_id) REFERENCES labels(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_msg_labels_label ON message_labels(label_id);

            CREATE TABLE IF NOT EXISTS mail_rules (
              id TEXT PRIMARY KEY,
              name TEXT NOT NULL,
              match_field TEXT NOT NULL,
              match_value TEXT NOT NULL,
              action_category TEXT NOT NULL DEFAULT '',
              action_label_id TEXT NOT NULL DEFAULT '',
              action_archive INTEGER NOT NULL DEFAULT 0,
              action_mark_read INTEGER NOT NULL DEFAULT 0,
              enabled INTEGER NOT NULL DEFAULT 1,
              created_at INTEGER NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())?;

        // Additive columns on messages (safe on existing vaults)
        let _ = conn.execute("ALTER TABLE messages ADD COLUMN category TEXT NOT NULL DEFAULT 'primary'", []);
        let _ = conn.execute("ALTER TABLE messages ADD COLUMN unsubscribe_url TEXT NOT NULL DEFAULT ''", []);
        let _ = conn.execute("ALTER TABLE messages ADD COLUMN unsubscribe_mailto TEXT NOT NULL DEFAULT ''", []);
        let _ = conn.execute("CREATE INDEX IF NOT EXISTS idx_messages_category ON messages(category, internal_date DESC)", []);

        // Seed starter labels once if empty
        let lbl_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM labels", [], |r| r.get(0))
            .unwrap_or(0);
        if lbl_count == 0 {
            let now = chrono::Utc::now().timestamp_millis();
            for (name, color) in [
                ("VIP Clients", "#CFA867"),
                ("Finance", "#178a4a"),
                ("Action Needed", "#d93d42"),
            ] {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO labels (id, name, color, created_at) VALUES (?, ?, ?, ?)",
                    params![Uuid::new_v4().to_string(), name, color, now],
                );
            }
        }

        // Seed starter slash snippets once if table is empty
        let snip_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM snippets", [], |r| r.get(0))
            .unwrap_or(0);
        if snip_count == 0 {
            let now = chrono::Utc::now().timestamp_millis();
            let starters = [
                ("intro", "Quick Intro", "Hi,\n\nGreat connecting. Let me know what time works best this week for a quick 15-minute call.\n\nBest,\\nAlex"),
                ("followup", "Polite Follow-Up", "Hi,\n\nFloating this back to the top of your inbox in case it got buried. Let me know your thoughts when you have a moment.\n\nBest,\\nAlex"),
                ("call", "Send Call Slot", "Hi,\n\nI have open slots tomorrow between 2 PM and 6 PM PKT (UTC+5). Reply with what works and I will send the calendar invite.\n\nBest,\\nAlex"),
            ];
            for (sc, title, body) in starters {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO snippets (id, shortcut, title, body, updated_at) VALUES (?, ?, ?, ?, ?)",
                    params![Uuid::new_v4().to_string(), sc, title, body, now],
                );
            }
        }

        // One-time backfill v3 of 5 Gmail-style categories (including snippet + sender name signals)
        let backfilled: Option<String> = conn
            .query_row("SELECT value_json FROM settings WHERE key = 'splitBackfillV3'", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        if backfilled.is_none() {
            let mut stmt = conn
                .prepare("SELECT id, from_name, from_email, subject, snippet, unsubscribe_url, unsubscribe_mailto FROM messages")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, String, String, String, String, String)> = stmt
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                })
                .map_err(|e| e.to_string())?
                .flatten()
                .collect();
            drop(stmt);
            for (id, from_name, from_email, subject, snippet, u1, u2) in rows {
                let is_vip: bool = conn
                    .query_row(
                        "SELECT 1 FROM vip_senders WHERE email = ?",
                        params![from_email.trim().to_lowercase()],
                        |_| Ok(true),
                    )
                    .optional()
                    .ok()
                    .flatten()
                    .unwrap_or(false);
                let cat = classify_message_category_full(
                    &from_name,
                    &from_email,
                    &subject,
                    &snippet,
                    !u1.is_empty() || !u2.is_empty(),
                    is_vip,
                );
                let _ = conn.execute("UPDATE messages SET category = ? WHERE id = ?", params![cat, id]);
            }
            let _ = conn.execute(
                "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('splitBackfillV3', 'true')",
                [],
            );
        }

        // One-time thread stitching so existing Sent replies join their Inbox conversation threads
        let stitched: Option<String> = conn
            .query_row("SELECT value_json FROM settings WHERE key = 'threadStitchV1'", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        if stitched.is_none() {
            let mut stmt = conn
                .prepare("SELECT id, account_id, subject, rfc_message_id, in_reply_to FROM messages ORDER BY internal_date ASC")
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, String, Option<String>, Option<String>)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
                .map_err(|e| e.to_string())?
                .flatten()
                .collect();
            drop(stmt);

            let mut msg_id_to_tk: HashMap<(String, String), String> = HashMap::new();
            for (id, acc_id, subj, rfc_id, in_reply) in rows {
                let mut tk = None;
                if let Some(ref ir) = in_reply {
                    let clean_ir = ir.trim().trim_matches(|c| c == '<' || c == '>').to_string();
                    if let Some(found) = msg_id_to_tk.get(&(acc_id.clone(), clean_ir)) {
                        tk = Some(found.clone());
                    }
                }
                let final_tk = tk.unwrap_or_else(|| normalize_thread_key(&acc_id, &subj, rfc_id.as_deref(), None, &[]));
                if let Some(ref rid) = rfc_id {
                    let clean_rid = rid.trim().trim_matches(|c| c == '<' || c == '>').to_string();
                    if !clean_rid.is_empty() {
                        msg_id_to_tk.insert((acc_id.clone(), clean_rid), final_tk.clone());
                    }
                }
                let _ = conn.execute("UPDATE messages SET thread_key = ? WHERE id = ?", params![final_tk, id]);
            }
            let _ = conn.execute(
                "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('threadStitchV1', 'true')",
                [],
            );
        }

        // One-time deduplication of Gmail All Mail / Sent / Inbox duplicate copies
        let deduped: Option<String> = conn
            .query_row("SELECT value_json FROM settings WHERE key = 'dedupMessagesV1'", [], |r| r.get(0))
            .optional()
            .ok()
            .flatten();
        if deduped.is_none() {
            // 1) Deduplicate exact (account_id, rfc_message_id) duplicates, keeping inbox > sent > drafts > archive > spam > trash
            let mut stmt = conn
                .prepare(
                    "SELECT id, account_id, LOWER(TRIM(rfc_message_id)) AS rid, folder, remote_uid, internal_date
                     FROM messages
                     WHERE rfc_message_id IS NOT NULL AND TRIM(rfc_message_id) != ''
                     ORDER BY
                       CASE folder
                         WHEN 'inbox' THEN 1
                         WHEN 'sent' THEN 2
                         WHEN 'drafts' THEN 3
                         WHEN 'archive' THEN 4
                         WHEN 'spam' THEN 5
                         ELSE 6
                       END ASC,
                       CASE WHEN remote_uid > 0 THEN 0 ELSE 1 END ASC,
                       internal_date DESC",
                )
                .map_err(|e| e.to_string())?;
            let rows: Vec<(String, String, String)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?
                .flatten()
                .collect();
            drop(stmt);

            let mut seen_rid: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
            let mut to_delete: Vec<String> = Vec::new();
            for (id, acc_id, rid) in rows {
                if !seen_rid.insert((acc_id, rid)) {
                    to_delete.push(id);
                }
            }

            // 2) Deduplicate local sent echoes (remote_uid = 0) that match an IMAP-synced message within 3 minutes
            let mut s2 = conn
                .prepare(
                    "SELECT a.id FROM messages a
                     JOIN messages b ON b.account_id = a.account_id
                       AND b.id != a.id
                       AND b.remote_uid > 0
                       AND LOWER(b.from_email) = LOWER(a.from_email)
                       AND LOWER(TRIM(b.subject)) = LOWER(TRIM(a.subject))
                       AND ABS(b.internal_date - a.internal_date) <= 180000
                     WHERE a.remote_uid = 0 AND a.folder = 'sent'",
                )
                .map_err(|e| e.to_string())?;
            let local_dups: Vec<String> = s2
                .query_map([], |r| r.get(0))
                .map_err(|e| e.to_string())?
                .flatten()
                .collect();
            drop(s2);
            to_delete.extend(local_dups);

            for del_id in to_delete {
                let _ = conn.execute("DELETE FROM messages_fts WHERE message_id = ?", params![&del_id]);
                let _ = conn.execute("DELETE FROM messages WHERE id = ?", params![&del_id]);
            }
            let _ = conn.execute(
                "INSERT OR REPLACE INTO settings (key, value_json) VALUES ('dedupMessagesV1', 'true')",
                [],
            );
        }

        Ok(Self {
            conn: Mutex::new(conn),
            master_key,
        })
    }

    pub fn get_raw_pin_hash(&self) -> Option<String> {
        let conn = self.conn.lock().unwrap();
        let val: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'pinHash'",
                [],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();
        val.and_then(|s| serde_json::from_str::<Option<String>>(&s).ok().flatten())
    }

    pub fn get_settings(&self) -> AppSettings {
        let conn = self.conn.lock().unwrap();
        let mut out = AppSettings::default();
        let mut stmt = match conn.prepare("SELECT key, value_json FROM settings") {
            Ok(s) => s,
            Err(_) => return out,
        };
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .ok();
        if let Some(iter) = rows {
            for item in iter.flatten() {
                let (k, vjson) = item;
                match k.as_str() {
                    "theme" => {
                        if let Ok(v) = serde_json::from_str::<String>(&vjson) {
                            out.theme = v;
                        }
                    }
                    "syncProfile" => {
                        if let Ok(v) = serde_json::from_str::<String>(&vjson) {
                            out.sync_profile = v;
                        }
                    }
                    "undoSendSecs" => {
                        if let Ok(v) = serde_json::from_str::<i64>(&vjson) {
                            out.undo_send_secs = v;
                        }
                    }
                    "blockRemoteImages" => {
                        if let Ok(v) = serde_json::from_str::<bool>(&vjson) {
                            out.block_remote_images = v;
                        }
                    }
                    "desktopNotifications" => {
                        if let Ok(v) = serde_json::from_str::<bool>(&vjson) {
                            out.desktop_notifications = v;
                        }
                    }
                    "compactDensity" => {
                        if let Ok(v) = serde_json::from_str::<bool>(&vjson) {
                            out.compact_density = v;
                        }
                    }
                    "signature" => {
                        if let Ok(v) = serde_json::from_str::<String>(&vjson) {
                            out.signature = v;
                        }
                    }
                    "pinHash" => {
                        if let Ok(v) = serde_json::from_str::<Option<String>>(&vjson) {
                            out.has_pin = v.as_deref().map(|x| !x.is_empty()).unwrap_or(false);
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    pub fn save_settings(&self, partial: &serde_json::Map<String, serde_json::Value>) -> Result<AppSettings, String> {
        let allowed = [
            "theme",
            "syncProfile",
            "undoSendSecs",
            "blockRemoteImages",
            "desktopNotifications",
            "compactDensity",
            "signature",
            "pinHash",
        ];
        {
            let mut conn = self.conn.lock().unwrap();
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            for (k, v) in partial {
                if !allowed.contains(&k.as_str()) {
                    continue;
                }
                let json_str = serde_json::to_string(v).map_err(|e| e.to_string())?;
                tx.execute(
                    "INSERT INTO settings (key, value_json) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                    params![k, json_str],
                )
                .map_err(|e| e.to_string())?;
            }
            tx.commit().map_err(|e| e.to_string())?;
        }
        Ok(self.get_settings())
    }

    pub fn upsert_account(&self, acc: UpsertAccountInput) -> Result<AccountSummary, String> {
        let mut id = acc.id.clone();
        {
            let conn = self.conn.lock().unwrap();
            if id.is_none() && !acc.is_demo && !acc.email.trim().is_empty() {
                id = conn
                    .query_row(
                        "SELECT id FROM accounts WHERE LOWER(email) = LOWER(?) AND is_demo = 0 LIMIT 1",
                        params![acc.email.trim()],
                        |r| r.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|e| e.to_string())?;
            }
            let final_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
            let creds_json = serde_json::to_string(&acc.credentials).map_err(|e| e.to_string())?;
            let creds_enc = encrypt_to_base64(&creds_json, &format!("account:{final_id}"), &self.master_key)?;
            let max_order: i64 = conn
                .query_row("SELECT COALESCE(MAX(tab_order), -1) FROM accounts", [], |r| r.get(0))
                .unwrap_or(-1);
            let now_ms = chrono::Utc::now().timestamp_millis();

            conn.execute(
                "INSERT INTO accounts (
                  id, provider, email, display_name, custom_label, color, auth_mode,
                  imap_host, imap_port, imap_secure, smtp_host, smtp_port, smtp_secure,
                  credentials_enc, signature, tab_order, status, last_error, last_synced_at, is_demo, created_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(id) DO UPDATE SET
                  provider = excluded.provider,
                  email = excluded.email,
                  display_name = excluded.display_name,
                  custom_label = excluded.custom_label,
                  color = excluded.color,
                  auth_mode = excluded.auth_mode,
                  imap_host = excluded.imap_host,
                  imap_port = excluded.imap_port,
                  imap_secure = excluded.imap_secure,
                  smtp_host = excluded.smtp_host,
                  smtp_port = excluded.smtp_port,
                  smtp_secure = excluded.smtp_secure,
                  credentials_enc = excluded.credentials_enc,
                  signature = excluded.signature,
                  status = excluded.status,
                  last_error = excluded.last_error",
                params![
                    final_id,
                    acc.provider,
                    acc.email.trim(),
                    if acc.display_name.is_empty() {
                        acc.email.split('@').next().unwrap_or("User").to_string()
                    } else {
                        acc.display_name
                    },
                    if acc.custom_label.is_empty() {
                        acc.email.trim().to_string()
                    } else {
                        acc.custom_label
                    },
                    acc.color,
                    acc.auth_mode,
                    acc.imap_host,
                    acc.imap_port as i64,
                    if acc.imap_secure { 1 } else { 0 },
                    acc.smtp_host,
                    acc.smtp_port as i64,
                    if acc.smtp_secure { 1 } else { 0 },
                    creds_enc,
                    acc.signature,
                    max_order + 1,
                    acc.status,
                    acc.last_error,
                    acc.last_synced_at,
                    if acc.is_demo { 1 } else { 0 },
                    now_ms
                ],
            )
            .map_err(|e| e.to_string())?;
            id = Some(final_id);
        }

        let target = id.unwrap();
        self.list_accounts()
            .into_iter()
            .find(|a| a.id == target)
            .ok_or_else(|| "Account not found after insert".to_string())
    }

    pub fn list_accounts(&self) -> Vec<AccountSummary> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT
              a.id, a.provider, a.email, a.display_name, a.custom_label, a.color, a.auth_mode,
              a.imap_host, a.imap_port, a.imap_secure, a.smtp_host, a.smtp_port, a.smtp_secure,
              a.signature, a.tab_order, a.status, a.last_error, a.last_synced_at, a.is_demo,
              (SELECT COUNT(*) FROM messages m WHERE m.account_id = a.id AND m.folder = 'inbox' AND m.is_unread = 1) AS unread_count,
              (SELECT COUNT(*) FROM messages m WHERE m.account_id = a.id) AS total_messages
            FROM accounts a
            ORDER BY a.tab_order ASC, a.created_at ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt
            .query_map([], |r| {
                Ok(AccountSummary {
                    id: r.get(0)?,
                    provider: r.get(1)?,
                    email: r.get(2)?,
                    display_name: r.get(3)?,
                    custom_label: r.get(4)?,
                    color: r.get(5)?,
                    auth_mode: r.get(6)?,
                    imap_host: r.get(7)?,
                    imap_port: r.get::<_, i64>(8)? as u16,
                    imap_secure: r.get::<_, i64>(9)? == 1,
                    smtp_host: r.get(10)?,
                    smtp_port: r.get::<_, i64>(11)? as u16,
                    smtp_secure: r.get::<_, i64>(12)? == 1,
                    signature: r.get(13)?,
                    tab_order: r.get(14)?,
                    status: r.get(15)?,
                    last_error: r.get(16)?,
                    last_synced_at: r.get(17)?,
                    is_demo: r.get::<_, i64>(18)? == 1,
                    unread_count: r.get(19)?,
                    total_messages: r.get(20)?,
                })
            })
            .ok();
        rows.map(|it| it.flatten().collect()).unwrap_or_default()
    }

    pub fn get_account_with_credentials(&self, account_id: &str) -> Option<AccountFull> {
        let summary = self.list_accounts().into_iter().find(|a| a.id == account_id)?;
        let conn = self.conn.lock().unwrap();
        let creds_enc: String = conn
            .query_row(
                "SELECT credentials_enc FROM accounts WHERE id = ?",
                params![account_id],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()?;
        let plain = decrypt_from_base64(&creds_enc, &format!("account:{account_id}"), &self.master_key).ok()?;
        let credentials: serde_json::Value = serde_json::from_str(&plain).ok()?;
        Some(AccountFull { summary, credentials })
    }

    pub fn update_account_credentials(&self, account_id: &str, creds: &serde_json::Value) -> Result<(), String> {
        let json = serde_json::to_string(creds).map_err(|e| e.to_string())?;
        let enc = encrypt_to_base64(&json, &format!("account:{account_id}"), &self.master_key)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE accounts SET credentials_enc = ? WHERE id = ?",
            params![enc, account_id],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_account_meta(
        &self,
        account_id: &str,
        custom_label: Option<&str>,
        color: Option<&str>,
        signature: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        if let Some(lbl) = custom_label {
            conn.execute(
                "UPDATE accounts SET custom_label = ? WHERE id = ?",
                params![lbl, account_id],
            )
            .map_err(|e| e.to_string())?;
        }
        if let Some(col) = color {
            conn.execute("UPDATE accounts SET color = ? WHERE id = ?", params![col, account_id])
                .map_err(|e| e.to_string())?;
        }
        if let Some(sig) = signature {
            conn.execute(
                "UPDATE accounts SET signature = ? WHERE id = ?",
                params![sig, account_id],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn update_account_status(&self, account_id: &str, status: &str, last_error: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let now_ms = chrono::Utc::now().timestamp_millis();
        if status == "connected" {
            let _ = conn.execute(
                "UPDATE accounts SET status = ?, last_error = ?, last_synced_at = ? WHERE id = ?",
                params![status, last_error, now_ms, account_id],
            );
        } else {
            let _ = conn.execute(
                "UPDATE accounts SET status = ?, last_error = ? WHERE id = ?",
                params![status, last_error, account_id],
            );
        }
    }

    pub fn reorder_accounts(&self, ordered_ids: &[String]) -> Vec<AccountSummary> {
        {
            let mut conn = self.conn.lock().unwrap();
            let tx_res = conn.transaction();
            if let Ok(tx) = tx_res {
                for (idx, id) in ordered_ids.iter().enumerate() {
                    let _ = tx.execute(
                        "UPDATE accounts SET tab_order = ? WHERE id = ?",
                        params![idx as i64, id],
                    );
                }
                let _ = tx.commit();
            }
        }
        self.list_accounts()
    }

    pub fn delete_account_completely(&self, account_id: &str) -> Result<(), String> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM messages_fts WHERE account_id = ?", params![account_id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM accounts WHERE id = ?", params![account_id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_folder_cursor(&self, account_id: &str, folder: &str) -> Option<(String, i64, i64)> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT remote_path, uid_validity, last_uid FROM folder_cursors WHERE account_id = ? AND folder = ?",
            params![account_id, folder],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn save_folder_cursor(&self, account_id: &str, folder: &str, remote_path: &str, uid_validity: i64, last_uid: i64) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT INTO folder_cursors (account_id, folder, remote_path, uid_validity, last_uid)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(account_id, folder) DO UPDATE SET
               remote_path = excluded.remote_path,
               uid_validity = excluded.uid_validity,
               last_uid = excluded.last_uid",
            params![account_id, folder, remote_path, uid_validity, last_uid],
        );
    }

    pub fn upsert_messages_batch(&self, account_id: &str, messages: Vec<MessageInput>) -> Result<usize, String> {
        if messages.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut inserted = 0usize;

        for m in messages {
            // Prevent duplicate copies across INBOX / [Gmail]/All Mail / [Gmail]/Sent Mail / local send
            let mut existing_match: Option<(String, String)> = None;
            if let Some(ref rid) = m.rfc_message_id {
                let clean_rid = rid.trim();
                if !clean_rid.is_empty() {
                    existing_match = tx
                        .query_row(
                            "SELECT id, folder FROM messages WHERE account_id = ? AND LOWER(TRIM(rfc_message_id)) = LOWER(?) LIMIT 1",
                            params![account_id, clean_rid],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .ok()
                        .flatten();
                }
            }
            if existing_match.is_none() && m.remote_uid > 0 && (m.folder == "sent" || m.folder == "archive") {
                // Match and replace local sent echo (remote_uid = 0) with the real IMAP message
                existing_match = tx
                    .query_row(
                        "SELECT id, folder FROM messages
                         WHERE account_id = ? AND remote_uid = 0 AND folder = 'sent'
                           AND LOWER(from_email) = LOWER(?)
                           AND LOWER(TRIM(subject)) = LOWER(TRIM(?))
                           AND ABS(internal_date - ?) <= 180000
                         LIMIT 1",
                        params![account_id, &m.from_email, &m.subject, m.internal_date],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .ok()
                    .flatten();
            }

            let folder_rank = |f: &str| -> i32 {
                match f {
                    "inbox" => 1,
                    "sent" => 2,
                    "drafts" => 3,
                    "archive" => 4,
                    "spam" => 5,
                    _ => 6,
                }
            };

            let (msg_id, effective_folder) = if let Some((ex_id, ex_folder)) = existing_match {
                let keep_folder = if folder_rank(&ex_folder) <= folder_rank(&m.folder) {
                    ex_folder
                } else {
                    m.folder.clone()
                };
                (ex_id, keep_folder)
            } else {
                let id = m.id.clone().unwrap_or_else(|| {
                    if m.remote_uid > 0 {
                        format!("{account_id}:{}:{}", m.remote_path, m.remote_uid)
                    } else {
                        Uuid::new_v4().to_string()
                    }
                });
                (id, m.folder.clone())
            };
            let thread_key = m.thread_key.clone().unwrap_or_else(|| {
                // First stitch to any existing message in this account referenced by in_reply_to or references
                let mut parent_tk: Option<String> = None;
                let mut candidates: Vec<&str> = Vec::new();
                if let Some(ir) = m.in_reply_to.as_deref() {
                    if !ir.trim().is_empty() {
                        candidates.push(ir.trim());
                    }
                }
                for rf in &m.references_list {
                    if !rf.trim().is_empty() {
                        candidates.push(rf.trim());
                    }
                }
                for cand in candidates {
                    let stripped = cand.trim_matches(|c| c == '<' || c == '>');
                    let bracketed = format!("<{stripped}>");
                    if let Ok(Some(found)) = tx
                        .query_row(
                            "SELECT thread_key FROM messages WHERE account_id = ? AND (rfc_message_id = ? OR rfc_message_id = ?) LIMIT 1",
                            params![account_id, stripped, bracketed],
                            |r| r.get::<_, String>(0),
                        )
                        .optional()
                    {
                        parent_tk = Some(found);
                        break;
                    }
                }
                parent_tk.unwrap_or_else(|| {
                    normalize_thread_key(
                        account_id,
                        &m.subject,
                        m.rfc_message_id.as_deref(),
                        None,
                        &[],
                    )
                })
            });

            let body_text_enc = encrypt_to_base64(&m.body_text, &format!("msg:{msg_id}:text"), &self.master_key)?;
            let body_html_enc = encrypt_to_base64(&m.body_html_sanitized, &format!("msg:{msg_id}:html"), &self.master_key)?;
            let to_json = serde_json::to_string(&m.to).unwrap_or_else(|_| "[]".to_string());
            let cc_json = serde_json::to_string(&m.cc).unwrap_or_else(|_| "[]".to_string());
            let refs_json = serde_json::to_string(&m.references_list).unwrap_or_else(|_| "[]".to_string());
            let has_att = m.attachments.iter().any(|a| !a.is_inline);
            let snippet = m.snippet.chars().take(240).collect::<String>();
            let is_vip: bool = tx
                .query_row(
                    "SELECT 1 FROM vip_senders WHERE email = ?",
                    params![m.from_email.trim().to_lowercase()],
                    |_| Ok(true),
                )
                .optional()
                .ok()
                .flatten()
                .unwrap_or(false);
            let category = classify_message_category_full(&m.from_name, &m.from_email, &m.subject, &snippet, false, is_vip);

            tx.execute(
                "INSERT INTO messages (
                  id, account_id, remote_uid, remote_path, folder, thread_key,
                  rfc_message_id, in_reply_to, references_json, from_name, from_email,
                  to_json, cc_json, subject, snippet, body_text_enc, body_html_enc,
                  has_remote_images, has_attachments, is_unread, is_starred, snoozed_until,
                  internal_date, size_bytes, is_demo, category
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(id) DO UPDATE SET
                  folder = excluded.folder,
                  is_unread = excluded.is_unread,
                  is_starred = excluded.is_starred,
                  snoozed_until = excluded.snoozed_until",
                params![
                    msg_id,
                    account_id,
                    m.remote_uid,
                    m.remote_path,
                    effective_folder,
                    thread_key,
                    m.rfc_message_id,
                    m.in_reply_to,
                    refs_json,
                    m.from_name,
                    m.from_email,
                    to_json,
                    cc_json,
                    m.subject,
                    snippet,
                    body_text_enc,
                    body_html_enc,
                    if m.has_remote_images { 1 } else { 0 },
                    if has_att { 1 } else { 0 },
                    if m.is_unread { 1 } else { 0 },
                    if m.is_starred { 1 } else { 0 },
                    m.snoozed_until,
                    m.internal_date,
                    m.size_bytes,
                    if m.is_demo { 1 } else { 0 },
                    category
                ],
            )
            .map_err(|e| e.to_string())?;

            let mut att_names = Vec::new();
            for att in &m.attachments {
                let att_id = att.id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
                att_names.push(att.filename.clone());
                let sha_hex = hex::encode(Sha256::digest(&att.data));
                let data_enc = encrypt_data(&att.data, &format!("att:{att_id}"), &self.master_key)?;
                tx.execute(
                    "INSERT OR REPLACE INTO attachments (
                      id, message_id, account_id, filename, mime_type, size_bytes, content_id, is_inline, sha256, data_enc
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![
                        att_id,
                        msg_id,
                        account_id,
                        att.filename,
                        att.mime_type,
                        att.data.len() as i64,
                        att.content_id,
                        if att.is_inline { 1 } else { 0 },
                        sha_hex,
                        data_enc
                    ],
                )
                .map_err(|e| e.to_string())?;
            }

            tx.execute("DELETE FROM messages_fts WHERE message_id = ?", params![msg_id])
                .map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO messages_fts (message_id, account_id, from_text, to_text, subject, body_text, attachment_names)
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                params![
                    msg_id,
                    account_id,
                    format!("{} {}", m.from_name, m.from_email),
                    format!("{} {}", m.to.join(" "), m.cc.join(" ")),
                    m.subject,
                    m.body_text.chars().take(12000).collect::<String>(),
                    att_names.join(" ")
                ],
            )
            .map_err(|e| e.to_string())?;

            if !m.from_email.is_empty() && m.from_email.contains('@') {
                let _ = tx.execute(
                    "INSERT INTO contacts (email, display_name, interaction_count, last_seen_at)
                     VALUES (?, ?, 1, ?)
                     ON CONFLICT(email) DO UPDATE SET
                       display_name = CASE WHEN excluded.display_name != '' THEN excluded.display_name ELSE contacts.display_name END,
                       interaction_count = contacts.interaction_count + 1,
                       last_seen_at = MAX(contacts.last_seen_at, excluded.last_seen_at)",
                    params![m.from_email.to_lowercase(), m.from_name, m.internal_date],
                );
            }
            inserted += 1;
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(inserted)
    }

    pub fn query_messages(&self, p: &QueryMessagesParams) -> Result<MessageListResponse, String> {
        let view_mode = p.view_mode.as_deref().unwrap_or("unified");
        let account_id = p.account_id.as_deref().unwrap_or("all");
        let folder = p.folder.as_deref().unwrap_or("inbox");
        let only_unread = p.unread.as_deref() == Some("1") || p.unread.as_deref() == Some("true");
        let only_starred = p.starred.as_deref() == Some("1") || p.starred.as_deref() == Some("true");
        let only_att = p.attachments.as_deref() == Some("1") || p.attachments.as_deref() == Some("true");
        let date_range = p.date_range.as_deref().unwrap_or("any");
        let provider = p.provider.as_deref().unwrap_or("all");
        let search_query = p.q.as_deref().unwrap_or("");
        let limit = p.limit.unwrap_or(60).clamp(1, 200);
        let offset = p.offset.unwrap_or(0).max(0);

        let ops = parse_search_operators(search_query);
        let mut wheres: Vec<String> = Vec::new();
        let mut binds: Vec<rusqlite::types::Value> = Vec::new();

        if view_mode != "unified" && !account_id.is_empty() && account_id != "all" {
            wheres.push("m.account_id = ?".to_string());
            binds.push(account_id.to_string().into());
        }

        let eff_folder = ops.in_folder.as_deref().unwrap_or(folder);
        match eff_folder {
            "starred" => {
                wheres.push("m.is_starred = 1 AND m.folder != 'trash'".to_string());
            }
            "snoozed" => {
                wheres.push("m.snoozed_until IS NOT NULL".to_string());
            }
            other => {
                wheres.push("m.folder = ?".to_string());
                binds.push(other.to_string().into());
            }
        }

        if only_unread || ops.is_unread {
            wheres.push("m.is_unread = 1".to_string());
        }
        if only_starred || ops.is_starred {
            wheres.push("m.is_starred = 1".to_string());
        }
        if only_att || ops.has_attachment {
            wheres.push("m.has_attachments = 1".to_string());
        }

        let eff_provider = ops.provider.as_deref().unwrap_or(provider);
        if !eff_provider.is_empty() && eff_provider != "all" {
            wheres.push("a.provider = ?".to_string());
            binds.push(eff_provider.to_string().into());
        }

        if eff_folder == "inbox" {
            if let Some(cat) = p.category.as_deref() {
                if cat == "default" {
                    wheres.push("m.category IN ('primary', 'updates', 'payments')".to_string());
                } else if matches!(cat, "primary" | "payments" | "updates" | "promotions" | "social") {
                    wheres.push("m.category = ?".to_string());
                    binds.push(cat.to_string().into());
                }
            }
        }
        if let Some(lid) = p.label_id.as_deref() {
            if !lid.is_empty() && lid != "all" {
                wheres.push("EXISTS(SELECT 1 FROM message_labels ml WHERE ml.message_id = m.id AND ml.label_id = ?)".to_string());
                binds.push(lid.to_string().into());
            }
        }

        if let Some(f) = &ops.from {
            wheres.push("(LOWER(m.from_email) LIKE ? OR LOWER(m.from_name) LIKE ?)".to_string());
            let pat = format!("%{f}%");
            binds.push(pat.clone().into());
            binds.push(pat.into());
        }
        if let Some(t) = &ops.to {
            wheres.push("LOWER(m.to_json) LIKE ?".to_string());
            binds.push(format!("%{t}%").into());
        }
        if let Some(s) = &ops.subject {
            wheres.push("LOWER(m.subject) LIKE ?".to_string());
            binds.push(format!("%{s}%").into());
        }

        let now_ms = chrono::Utc::now().timestamp_millis();
        match date_range {
            "today" => {
                wheres.push("m.internal_date >= ?".to_string());
                binds.push((now_ms - 86_400_000).into());
            }
            "7d" => {
                wheres.push("m.internal_date >= ?".to_string());
                binds.push((now_ms - 7 * 86_400_000).into());
            }
            "30d" => {
                wheres.push("m.internal_date >= ?".to_string());
                binds.push((now_ms - 30 * 86_400_000).into());
            }
            _ => {}
        }

        let fts_match = build_fts_match_query(&ops.free_text);
        let fts_join = if !fts_match.is_empty() {
            wheres.push("messages_fts MATCH ?".to_string());
            binds.push(fts_match.into());
            "JOIN messages_fts ON messages_fts.message_id = m.id"
        } else {
            ""
        };

        let where_sql = if wheres.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", wheres.join(" AND "))
        };

        let conn = self.conn.lock().unwrap();
        let count_sql = format!(
            "SELECT COUNT(*) AS cnt FROM (
               SELECT m.thread_key
               FROM messages m
               JOIN accounts a ON a.id = m.account_id
               {fts_join}
               {where_sql}
               GROUP BY m.thread_key
             )"
        );
        let total_count: i64 = conn
            .query_row(
                &count_sql,
                rusqlite::params_from_iter(binds.iter()),
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;

        let list_sql = format!(
            "SELECT
              m.id, m.account_id, m.folder, m.thread_key, m.from_name, m.from_email,
              m.subject, m.snippet, m.has_remote_images, m.has_attachments,
              MAX(m.is_unread) AS is_unread, MAX(m.is_starred) AS is_starred,
              m.snoozed_until, MAX(m.internal_date) AS internal_date,
              COUNT(*) AS thread_count,
              a.provider, a.custom_label AS account_label, a.color AS account_color, a.email AS account_email,
              m.category,
              EXISTS(SELECT 1 FROM vip_senders v WHERE v.email = LOWER(m.from_email)) AS is_vip
            FROM messages m
            JOIN accounts a ON a.id = m.account_id
            {fts_join}
            {where_sql}
            GROUP BY m.thread_key
            ORDER BY MAX(m.internal_date) DESC
            LIMIT ? OFFSET ?"
        );

        let mut list_binds = binds;
        list_binds.push(limit.into());
        list_binds.push(offset.into());

        let mut stmt = conn.prepare(&list_sql).map_err(|e| e.to_string())?;
        let items: Vec<MessageRow> = stmt
            .query_map(rusqlite::params_from_iter(list_binds.iter()), |r| {
                Ok(MessageRow {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    folder: r.get(2)?,
                    thread_key: r.get(3)?,
                    from_name: r.get(4)?,
                    from_email: r.get(5)?,
                    subject: r.get(6)?,
                    snippet: r.get(7)?,
                    has_remote_images: r.get::<_, i64>(8)? == 1,
                    has_attachments: r.get::<_, i64>(9)? == 1,
                    is_unread: r.get::<_, i64>(10)? == 1,
                    is_starred: r.get::<_, i64>(11)? == 1,
                    snoozed_until: r.get(12)?,
                    internal_date: r.get(13)?,
                    thread_count: r.get(14)?,
                    provider: r.get(15)?,
                    account_label: r.get(16)?,
                    account_color: r.get(17)?,
                    account_email: r.get(18)?,
                    category: r.get(19)?,
                    is_vip: r.get::<_, i64>(20)? == 1,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();

        let has_more = offset + (items.len() as i64) < total_count;
        Ok(MessageListResponse {
            items,
            total_count,
            has_more,
        })
    }

    pub fn is_sender_trusted(&self, email: &str) -> bool {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT 1 FROM trusted_senders WHERE email = ?",
            params![email.trim().to_lowercase()],
            |_| Ok(true),
        )
        .optional()
        .ok()
        .flatten()
        .unwrap_or(false)
    }

    pub fn trust_sender(&self, email: &str) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "INSERT OR REPLACE INTO trusted_senders (email, trusted_at) VALUES (?, ?)",
            params![email.trim().to_lowercase(), chrono::Utc::now().timestamp_millis()],
        );
    }

    pub fn get_thread_messages(&self, thread_key: &str, force_load_images: bool) -> Result<Vec<ThreadMessage>, String> {
        let settings = self.get_settings();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT m.id, m.account_id, m.folder, m.thread_key, m.rfc_message_id,
                        m.from_name, m.from_email, m.to_json, m.cc_json, m.subject,
                        m.snippet, m.body_text_enc, m.body_html_enc,
                        m.has_remote_images, m.has_attachments, m.is_unread, m.is_starred, m.internal_date,
                        a.provider, a.custom_label AS account_label, a.color AS account_color, a.email AS account_email,
                        m.category, m.unsubscribe_url, m.unsubscribe_mailto,
                        EXISTS(SELECT 1 FROM vip_senders v WHERE v.email = LOWER(m.from_email)) AS is_vip
                 FROM messages m
                 JOIN accounts a ON a.id = m.account_id
                 WHERE m.thread_key = ?
                 ORDER BY m.internal_date ASC",
            )
            .map_err(|e| e.to_string())?;

        struct RawMsg {
            id: String,
            account_id: String,
            folder: String,
            thread_key: String,
            rfc_message_id: Option<String>,
            from_name: String,
            from_email: String,
            to_json: String,
            cc_json: String,
            subject: String,
            snippet: String,
            body_text_enc: String,
            body_html_enc: String,
            has_remote_images: bool,
            has_attachments: bool,
            is_unread: bool,
            is_starred: bool,
            internal_date: i64,
            provider: String,
            account_label: String,
            account_color: String,
            account_email: String,
            category: String,
            unsubscribe_url: String,
            unsubscribe_mailto: String,
            is_vip: bool,
        }

        let rows: Vec<RawMsg> = stmt
            .query_map(params![thread_key], |r| {
                Ok(RawMsg {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    folder: r.get(2)?,
                    thread_key: r.get(3)?,
                    rfc_message_id: r.get(4)?,
                    from_name: r.get(5)?,
                    from_email: r.get(6)?,
                    to_json: r.get(7)?,
                    cc_json: r.get(8)?,
                    subject: r.get(9)?,
                    snippet: r.get(10)?,
                    body_text_enc: r.get(11)?,
                    body_html_enc: r.get(12)?,
                    has_remote_images: r.get::<_, i64>(13)? == 1,
                    has_attachments: r.get::<_, i64>(14)? == 1,
                    is_unread: r.get::<_, i64>(15)? == 1,
                    is_starred: r.get::<_, i64>(16)? == 1,
                    internal_date: r.get(17)?,
                    provider: r.get(18)?,
                    account_label: r.get(19)?,
                    account_color: r.get(20)?,
                    account_email: r.get(21)?,
                    category: r.get(22)?,
                    unsubscribe_url: r.get(23)?,
                    unsubscribe_mailto: r.get(24)?,
                    is_vip: r.get::<_, i64>(25)? == 1,
                })
            })
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();

        let mut att_stmt = conn
            .prepare("SELECT id, filename, mime_type, size_bytes, is_inline FROM attachments WHERE message_id = ?")
            .map_err(|e| e.to_string())?;
        let mut trust_stmt = conn
            .prepare("SELECT 1 FROM trusted_senders WHERE email = ?")
            .map_err(|e| e.to_string())?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let body_text = decrypt_from_base64(&r.body_text_enc, &format!("msg:{}:text", r.id), &self.master_key)
                .unwrap_or_default();
            let mut body_html = decrypt_from_base64(&r.body_html_enc, &format!("msg:{}:html", r.id), &self.master_key)
                .unwrap_or_default();
            let trusted = trust_stmt
                .query_row(params![r.from_email.to_lowercase()], |_| Ok(true))
                .optional()
                .ok()
                .flatten()
                .unwrap_or(false);
            let should_load = force_load_images || r.folder != "spam" || trusted;
            if should_load && r.has_remote_images {
                body_html = activate_remote_images(&body_html);
            }

            let attachments: Vec<AttachmentMeta> = att_stmt
                .query_map(params![r.id], |a| {
                    Ok(AttachmentMeta {
                        id: a.get(0)?,
                        filename: a.get(1)?,
                        mime_type: a.get(2)?,
                        size_bytes: a.get(3)?,
                        is_inline: a.get::<_, i64>(4)? == 1,
                    })
                })
                .map_err(|e| e.to_string())?
                .flatten()
                .filter(|a| !a.is_inline)
                .collect();

            out.push(ThreadMessage {
                id: r.id,
                account_id: r.account_id,
                account_label: r.account_label,
                account_email: r.account_email,
                account_color: r.account_color,
                provider: r.provider,
                folder: r.folder,
                thread_key: r.thread_key,
                rfc_message_id: r.rfc_message_id,
                from_name: r.from_name,
                from_email: r.from_email,
                to: serde_json::from_str(&r.to_json).unwrap_or_default(),
                cc: serde_json::from_str(&r.cc_json).unwrap_or_default(),
                subject: r.subject,
                snippet: r.snippet,
                body_text,
                body_html,
                has_remote_images: r.has_remote_images,
                images_loaded: should_load,
                has_attachments: r.has_attachments,
                is_unread: r.is_unread,
                is_starred: r.is_starred,
                internal_date: r.internal_date,
                attachments,
                category: r.category,
                is_vip: r.is_vip,
                unsubscribe_url: r.unsubscribe_url,
                unsubscribe_mailto: r.unsubscribe_mailto,
            });
        }
        Ok(out)
    }

    pub fn get_attachment_decrypted(&self, attachment_id: &str) -> Result<Option<(String, String, Vec<u8>)>, String> {
        let conn = self.conn.lock().unwrap();
        let row: Option<(String, String, Vec<u8>)> = conn
            .query_row(
                "SELECT filename, mime_type, data_enc FROM attachments WHERE id = ?",
                params![attachment_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some((filename, mime_type, data_enc)) = row else {
            return Ok(None);
        };
        let plain = decrypt_data(&data_enc, &format!("att:{attachment_id}"), &self.master_key)?;
        Ok(Some((filename, mime_type, plain)))
    }

    pub fn set_message_flags(
        &self,
        message_ids: &[String],
        folder: Option<&str>,
        is_unread: Option<bool>,
        is_starred: Option<bool>,
        snoozed_until: Option<Option<i64>>,
    ) -> Result<(), String> {
        if message_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for id in message_ids {
            if let Some(f) = folder {
                tx.execute("UPDATE messages SET folder = ? WHERE id = ?", params![f, id])
                    .map_err(|e| e.to_string())?;
            }
            if let Some(u) = is_unread {
                tx.execute(
                    "UPDATE messages SET is_unread = ? WHERE id = ?",
                    params![if u { 1 } else { 0 }, id],
                )
                .map_err(|e| e.to_string())?;
            }
            if let Some(s) = is_starred {
                tx.execute(
                    "UPDATE messages SET is_starred = ? WHERE id = ?",
                    params![if s { 1 } else { 0 }, id],
                )
                .map_err(|e| e.to_string())?;
            }
            if let Some(sn) = snoozed_until {
                tx.execute("UPDATE messages SET snoozed_until = ? WHERE id = ?", params![sn, id])
                    .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn delete_messages_permanently(&self, message_ids: &[String]) -> Result<(), String> {
        if message_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        for id in message_ids {
            tx.execute("DELETE FROM messages_fts WHERE message_id = ?", params![id])
                .map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM messages WHERE id = ?", params![id])
                .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn wake_expired_snoozes(&self, now_ms: i64) -> Vec<String> {
        let mut conn = self.conn.lock().unwrap();
        let ids: Vec<String> = {
            let mut stmt = match conn.prepare(
                "SELECT id FROM messages WHERE snoozed_until IS NOT NULL AND snoozed_until <= ?",
            ) {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };
            stmt.query_map(params![now_ms], |r| r.get(0))
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        };
        if !ids.is_empty() {
            let tx_res = conn.transaction();
            if let Ok(tx) = tx_res {
                for id in &ids {
                    let _ = tx.execute(
                        "UPDATE messages SET folder = 'inbox', snoozed_until = NULL, is_unread = 1 WHERE id = ?",
                        params![id],
                    );
                }
                let _ = tx.commit();
            }
        }
        ids
    }

    pub fn list_contacts(&self, query: &str) -> Vec<ContactItem> {
        let conn = self.conn.lock().unwrap();
        let pat = format!("%{}%", query.trim().to_lowercase());
        let mut stmt = match conn.prepare(
            "SELECT email, display_name, interaction_count
             FROM contacts
             WHERE LOWER(email) LIKE ? OR LOWER(display_name) LIKE ?
             ORDER BY interaction_count DESC, last_seen_at DESC
             LIMIT 12",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map(params![pat, pat], |r| {
            Ok(ContactItem {
                email: r.get(0)?,
                display_name: r.get(1)?,
                interaction_count: r.get(2)?,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn get_vault_stats(&self) -> VaultStats {
        let conn = self.conn.lock().unwrap();
        let total_messages: i64 = conn
            .query_row("SELECT COUNT(*) FROM messages", [], |r| r.get(0))
            .unwrap_or(0);
        let total_unread: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE folder = 'inbox' AND is_unread = 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let snoozed_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE snoozed_until IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let mut by_provider = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT a.provider, COUNT(m.id) AS total,
                    SUM(CASE WHEN m.folder = 'inbox' AND m.is_unread = 1 THEN 1 ELSE 0 END) AS unread
             FROM accounts a
             LEFT JOIN messages m ON m.account_id = a.id
             GROUP BY a.provider",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(ProviderCount {
                    provider: r.get(0)?,
                    total: r.get(1)?,
                    unread: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                })
            }) {
                by_provider = rows.flatten().collect();
            }
        }

        let mut folder_counts: HashMap<String, i64> = HashMap::new();
        for k in ["inbox", "starred", "snoozed", "sent", "drafts", "archive", "spam", "trash"] {
            folder_counts.insert(k.to_string(), 0);
        }
        if let Ok(mut stmt) = conn.prepare("SELECT folder, COUNT(*) FROM messages GROUP BY folder") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                for (f, c) in rows.flatten() {
                    folder_counts.insert(f, c);
                }
            }
        }
        let inbox_unread: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE folder = 'inbox' AND is_unread = 1",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let starred_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE is_starred = 1 AND folder != 'trash'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        folder_counts.insert("inbox".to_string(), inbox_unread);
        folder_counts.insert("starred".to_string(), starred_count);
        folder_counts.insert("snoozed".to_string(), snoozed_count);

        let mut daily_activity = Vec::with_capacity(7);
        let today = chrono::Local::now().date_naive();
        for i in (0..7).rev() {
            let day = today - chrono::Duration::days(i);
            let start_ms = day
                .and_hms_opt(0, 0, 0)
                .unwrap()
                .and_local_timezone(chrono::Local)
                .unwrap()
                .timestamp_millis();
            let end_ms = start_ms + 86_400_000;
            let cnt: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM messages WHERE internal_date >= ? AND internal_date < ?",
                    params![start_ms, end_ms],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let label = match day.weekday() {
                chrono::Weekday::Mon => "Mon",
                chrono::Weekday::Tue => "Tue",
                chrono::Weekday::Wed => "Wed",
                chrono::Weekday::Thu => "Thu",
                chrono::Weekday::Fri => "Fri",
                chrono::Weekday::Sat => "Sat",
                chrono::Weekday::Sun => "Sun",
            };
            daily_activity.push(DayActivity {
                label: label.to_string(),
                count: cnt,
            });
        }

        let has_demo: bool = conn
            .query_row("SELECT 1 FROM accounts WHERE is_demo = 1 LIMIT 1", [], |_| Ok(true))
            .optional()
            .ok()
            .flatten()
            .unwrap_or(false);

        VaultStats {
            total_messages,
            total_unread,
            snoozed_count,
            by_provider,
            folder_counts,
            daily_activity,
            has_demo,
        }
    }

    pub fn save_oauth_client(&self, provider: &str, client_id: &str, client_secret: Option<&str>) -> Result<SavedOAuthProviders, String> {
        let clean_id = client_id.trim();
        if clean_id.is_empty() {
            return Err("OAuth Client ID is required".to_string());
        }
        let payload = serde_json::json!({
            "clientId": clean_id,
            "clientSecret": client_secret.map(|s| s.trim()).filter(|s| !s.is_empty()),
        });
        let enc = encrypt_to_base64(
            &serde_json::to_string(&payload).map_err(|e| e.to_string())?,
            &format!("oauth_client:{provider}"),
            &self.master_key,
        )?;
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(
                "INSERT INTO oauth_clients (provider, config_enc, updated_at) VALUES (?, ?, ?)
                 ON CONFLICT(provider) DO UPDATE SET config_enc = excluded.config_enc, updated_at = excluded.updated_at",
                params![provider, enc, chrono::Utc::now().timestamp_millis()],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(self.list_saved_oauth_providers())
    }

    pub fn get_oauth_client(&self, provider: &str) -> Option<(String, Option<String>)> {
        let conn = self.conn.lock().unwrap();
        let enc: String = conn
            .query_row(
                "SELECT config_enc FROM oauth_clients WHERE provider = ?",
                params![provider],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten()?;
        let plain = decrypt_from_base64(&enc, &format!("oauth_client:{provider}"), &self.master_key).ok()?;
        let v: serde_json::Value = serde_json::from_str(&plain).ok()?;
        let cid = v.get("clientId")?.as_str()?.to_string();
        let csec = v.get("clientSecret").and_then(|s| s.as_str()).map(|s| s.to_string());
        Some((cid, csec))
    }

    pub fn list_saved_oauth_providers(&self) -> SavedOAuthProviders {
        let make = |provider: &str| -> SavedOAuthStatus {
            if let Some((cid, _)) = self.get_oauth_client(provider) {
                let preview = if cid.len() > 14 {
                    format!("{}...", &cid[..12])
                } else {
                    cid
                };
                SavedOAuthStatus {
                    configured: true,
                    client_id_preview: preview,
                }
            } else {
                SavedOAuthStatus {
                    configured: false,
                    client_id_preview: String::new(),
                }
            }
        };
        SavedOAuthProviders {
            google: make("google"),
            outlook: make("outlook"),
        }
    }

    pub fn clear_demo_data(&self) -> usize {
        let demo_ids: Vec<String> = {
            let conn = self.conn.lock().unwrap();
            let mut stmt = match conn.prepare("SELECT id FROM accounts WHERE is_demo = 1") {
                Ok(s) => s,
                Err(_) => return 0,
            };
            stmt.query_map([], |r| r.get(0))
                .ok()
                .map(|it| it.flatten().collect())
                .unwrap_or_default()
        };
        let count = demo_ids.len();
        for id in demo_ids {
            let _ = self.delete_account_completely(&id);
        }
        count
    }

    pub fn upsert_calendar_event(
        &self,
        account_id: &str,
        ev: &CalendarEventInput,
    ) -> Result<CalendarEventItem, String> {
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();

        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM calendar_events WHERE account_id = ? AND remote_id = ?",
                params![account_id, &ev.remote_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;

        let id = ev
            .id
            .clone()
            .or(existing_id)
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let desc_enc = encrypt_to_base64(&ev.description, &format!("cal:{id}:desc"), &self.master_key)?;
        let attendees_json = serde_json::to_string(&ev.attendees).unwrap_or_else(|_| "[]".to_string());

        conn.execute(
            "INSERT INTO calendar_events (
                id, account_id, remote_id, calendar_id, title, description_enc, location,
                start_ms, end_ms, all_day, status, response_status, attendees_json,
                meeting_url, etag, raw_href, is_demo, updated_at
             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(account_id, remote_id) DO UPDATE SET
                calendar_id = excluded.calendar_id,
                title = excluded.title,
                description_enc = excluded.description_enc,
                location = excluded.location,
                start_ms = excluded.start_ms,
                end_ms = excluded.end_ms,
                all_day = excluded.all_day,
                status = excluded.status,
                response_status = excluded.response_status,
                attendees_json = excluded.attendees_json,
                meeting_url = excluded.meeting_url,
                etag = excluded.etag,
                raw_href = excluded.raw_href,
                updated_at = excluded.updated_at",
            params![
                &id,
                account_id,
                &ev.remote_id,
                &ev.calendar_id,
                &ev.title,
                &desc_enc,
                &ev.location,
                ev.start_ms,
                ev.end_ms,
                if ev.all_day { 1 } else { 0 },
                &ev.status,
                &ev.response_status,
                &attendees_json,
                &ev.meeting_url,
                &ev.etag,
                &ev.raw_href,
                if ev.is_demo { 1 } else { 0 },
                now,
            ],
        )
        .map_err(|e| e.to_string())?;

        drop(conn);
        self.get_calendar_event(&id)?
            .ok_or_else(|| "Failed to load saved calendar event".to_string())
    }

    pub fn upsert_calendar_events_batch(
        &self,
        account_id: &str,
        events: Vec<CalendarEventInput>,
        prune_window: Option<(i64, i64)>,
    ) -> Result<usize, String> {
        let now = chrono::Utc::now().timestamp_millis();
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let mut kept_remote_ids: Vec<String> = Vec::with_capacity(events.len());
        let mut count = 0usize;

        for ev in events {
            let existing_id: Option<String> = tx
                .query_row(
                    "SELECT id FROM calendar_events WHERE account_id = ? AND remote_id = ?",
                    params![account_id, &ev.remote_id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(|e| e.to_string())?;

            let id = ev
                .id
                .clone()
                .or(existing_id)
                .unwrap_or_else(|| Uuid::new_v4().to_string());
            let desc_enc =
                encrypt_to_base64(&ev.description, &format!("cal:{id}:desc"), &self.master_key)?;
            let attendees_json =
                serde_json::to_string(&ev.attendees).unwrap_or_else(|_| "[]".to_string());

            tx.execute(
                "INSERT INTO calendar_events (
                    id, account_id, remote_id, calendar_id, title, description_enc, location,
                    start_ms, end_ms, all_day, status, response_status, attendees_json,
                    meeting_url, etag, raw_href, is_demo, updated_at
                 ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(account_id, remote_id) DO UPDATE SET
                    calendar_id = excluded.calendar_id,
                    title = excluded.title,
                    description_enc = excluded.description_enc,
                    location = excluded.location,
                    start_ms = excluded.start_ms,
                    end_ms = excluded.end_ms,
                    all_day = excluded.all_day,
                    status = excluded.status,
                    response_status = excluded.response_status,
                    attendees_json = excluded.attendees_json,
                    meeting_url = excluded.meeting_url,
                    etag = excluded.etag,
                    raw_href = excluded.raw_href,
                    updated_at = excluded.updated_at",
                params![
                    &id,
                    account_id,
                    &ev.remote_id,
                    &ev.calendar_id,
                    &ev.title,
                    &desc_enc,
                    &ev.location,
                    ev.start_ms,
                    ev.end_ms,
                    if ev.all_day { 1 } else { 0 },
                    &ev.status,
                    &ev.response_status,
                    &attendees_json,
                    &ev.meeting_url,
                    &ev.etag,
                    &ev.raw_href,
                    if ev.is_demo { 1 } else { 0 },
                    now,
                ],
            )
            .map_err(|e| e.to_string())?;
            kept_remote_ids.push(ev.remote_id);
            count += 1;
        }

        // Prune remote events deleted on server within the synced window (keep local-* events)
        if let Some((w_start, w_end)) = prune_window {
            let mut stmt = tx
                .prepare(
                    "SELECT id, remote_id FROM calendar_events
                     WHERE account_id = ? AND start_ms >= ? AND start_ms <= ? AND remote_id NOT LIKE 'local-%'",
                )
                .map_err(|e| e.to_string())?;
            let existing: Vec<(String, String)> = stmt
                .query_map(params![account_id, w_start, w_end], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| e.to_string())?
                .flatten()
                .collect();
            drop(stmt);
            for (eid, rid) in existing {
                if !kept_remote_ids.iter().any(|k| k == &rid) {
                    let _ = tx.execute("DELETE FROM calendar_events WHERE id = ?", params![eid]);
                }
            }
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(count)
    }

    pub fn query_calendar_events(
        &self,
        start_ms: i64,
        end_ms: i64,
        account_id: Option<&str>,
    ) -> Result<Vec<CalendarEventItem>, String> {
        let conn = self.conn.lock().unwrap();
        let mut sql = String::from(
            "SELECT e.id, e.account_id, e.remote_id, e.calendar_id, e.title, e.description_enc,
                    e.location, e.start_ms, e.end_ms, e.all_day, e.status, e.response_status,
                    e.attendees_json, e.meeting_url, e.etag, e.raw_href, e.is_demo,
                    a.email, a.custom_label, a.color, a.provider
             FROM calendar_events e
             JOIN accounts a ON a.id = e.account_id
             WHERE e.end_ms >= ? AND e.start_ms <= ?",
        );
        let mut params_vec: Vec<rusqlite::types::Value> = vec![start_ms.into(), end_ms.into()];
        if let Some(acc) = account_id {
            if !acc.is_empty() && acc != "all" {
                sql.push_str(" AND e.account_id = ?");
                params_vec.push(acc.to_string().into());
            }
        }
        sql.push_str(" ORDER BY e.start_ms ASC, e.all_day DESC");

        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params_vec), |r| {
                let id: String = r.get(0)?;
                let desc_enc: String = r.get(5)?;
                let attendees_json: String = r.get(12)?;
                Ok((
                    id,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    desc_enc,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)? != 0,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                    attendees_json,
                    r.get::<_, String>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, String>(15)?,
                    r.get::<_, i64>(16)? != 0,
                    r.get::<_, String>(17)?,
                    r.get::<_, String>(18)?,
                    r.get::<_, String>(19)?,
                    r.get::<_, String>(20)?,
                ))
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for row in rows.flatten() {
            let desc = decrypt_from_base64(&row.5, &format!("cal:{}:desc", row.0), &self.master_key)
                .unwrap_or_default();
            let attendees: Vec<CalendarAttendee> =
                serde_json::from_str(&row.12).unwrap_or_default();
            out.push(CalendarEventItem {
                id: row.0,
                account_id: row.1,
                remote_id: row.2,
                calendar_id: row.3,
                title: row.4,
                description: desc,
                location: row.6,
                start_ms: row.7,
                end_ms: row.8,
                all_day: row.9,
                status: row.10,
                response_status: row.11,
                attendees,
                meeting_url: row.13,
                etag: row.14,
                raw_href: row.15,
                is_demo: row.16,
                account_email: row.17,
                account_label: row.18,
                account_color: row.19,
                account_provider: row.20,
            });
        }
        Ok(out)
    }

    pub fn get_calendar_event(&self, event_id: &str) -> Result<Option<CalendarEventItem>, String> {
        let conn = self.conn.lock().unwrap();
        let row = conn
            .query_row(
                "SELECT e.id, e.account_id, e.remote_id, e.calendar_id, e.title, e.description_enc,
                        e.location, e.start_ms, e.end_ms, e.all_day, e.status, e.response_status,
                        e.attendees_json, e.meeting_url, e.etag, e.raw_href, e.is_demo,
                        a.email, a.custom_label, a.color, a.provider
                 FROM calendar_events e
                 JOIN accounts a ON a.id = e.account_id
                 WHERE e.id = ?",
                params![event_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, String>(6)?,
                        r.get::<_, i64>(7)?,
                        r.get::<_, i64>(8)?,
                        r.get::<_, i64>(9)? != 0,
                        r.get::<_, String>(10)?,
                        r.get::<_, String>(11)?,
                        r.get::<_, String>(12)?,
                        r.get::<_, String>(13)?,
                        r.get::<_, String>(14)?,
                        r.get::<_, String>(15)?,
                        r.get::<_, i64>(16)? != 0,
                        r.get::<_, String>(17)?,
                        r.get::<_, String>(18)?,
                        r.get::<_, String>(19)?,
                        r.get::<_, String>(20)?,
                    ))
                },
            )
            .optional()
            .map_err(|e| e.to_string())?;

        Ok(row.map(|r| {
            let desc = decrypt_from_base64(&r.5, &format!("cal:{}:desc", r.0), &self.master_key)
                .unwrap_or_default();
            let attendees: Vec<CalendarAttendee> = serde_json::from_str(&r.12).unwrap_or_default();
            CalendarEventItem {
                id: r.0,
                account_id: r.1,
                remote_id: r.2,
                calendar_id: r.3,
                title: r.4,
                description: desc,
                location: r.6,
                start_ms: r.7,
                end_ms: r.8,
                all_day: r.9,
                status: r.10,
                response_status: r.11,
                attendees,
                meeting_url: r.13,
                etag: r.14,
                raw_href: r.15,
                is_demo: r.16,
                account_email: r.17,
                account_label: r.18,
                account_color: r.19,
                account_provider: r.20,
            }
        }))
    }

    pub fn delete_calendar_event(&self, event_id: &str) -> Result<Option<CalendarEventItem>, String> {
        let existing = self.get_calendar_event(event_id)?;
        if existing.is_some() {
            let conn = self.conn.lock().unwrap();
            conn.execute("DELETE FROM calendar_events WHERE id = ?", params![event_id])
                .map_err(|e| e.to_string())?;
        }
        Ok(existing)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarAttendee {
    pub email: String,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct CalendarEventInput {
    pub id: Option<String>,
    pub remote_id: String,
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub status: String,
    pub response_status: String,
    pub attendees: Vec<CalendarAttendee>,
    pub meeting_url: String,
    pub etag: String,
    pub raw_href: String,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarEventItem {
    pub id: String,
    pub account_id: String,
    pub remote_id: String,
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub all_day: bool,
    pub status: String,
    pub response_status: String,
    pub attendees: Vec<CalendarAttendee>,
    pub meeting_url: String,
    pub etag: String,
    pub raw_href: String,
    pub is_demo: bool,
    pub account_email: String,
    pub account_label: String,
    pub account_color: String,
    pub account_provider: String,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUpItem {
    pub id: String,
    pub account_id: String,
    pub thread_key: String,
    pub subject: String,
    pub recipient: String,
    pub remind_at: i64,
    pub status: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnippetItem {
    pub id: String,
    pub shortcut: String,
    pub title: String,
    pub body: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledSendItem {
    pub id: String,
    pub account_id: String,
    pub send_at: i64,
    pub to_preview: String,
    pub subject: String,
    pub status: String,
    pub last_error: Option<String>,
    pub created_at: i64,
}

pub fn classify_message_category(
    from_email: &str,
    subject: &str,
    has_unsubscribe: bool,
    is_vip: bool,
) -> &'static str {
    classify_message_category_full("", from_email, subject, "", has_unsubscribe, is_vip)
}

pub fn classify_message_category_full(
    from_name: &str,
    from_email: &str,
    subject: &str,
    snippet: &str,
    has_unsubscribe: bool,
    is_vip: bool,
) -> &'static str {
    if is_vip {
        return "primary";
    }
    let name_l = from_name.trim().to_lowercase();
    let email_l = from_email.trim().to_lowercase();
    let subj_l = subject.trim().to_lowercase();
    let snip_l = snippet.trim().to_lowercase();
    let combined = format!("{subj_l} {snip_l}");

    // 1. Payments, Finance, Payouts, Banks & Invoices
    let payment_domains = [
        "stripe.com",
        "wise.com",
        "paypal.com",
        "payoneer.com",
        "mercury.com",
        "brex.com",
        "paddle.com",
        "lemonsqueezy.com",
        "razorpay.com",
        "jazzcash.com.pk",
        "nayapay.com",
        "sadapay.pk",
        "meezanbank.com",
        "hbl.com",
        "ubldigital.com",
        "ubl.com.pk",
        "alfalah.com",
    ];
    let payment_words = [
        "payout",
        "invoice",
        "receipt",
        "payment",
        "wire transfer",
        "transfer received",
        "billing",
        "debit card",
        "credit card",
        "bank statement",
        "refund",
        "subscription renewed",
        "order confirmed",
        "transaction",
    ];
    if payment_domains.iter().any(|d| email_l.ends_with(d))
        || name_l == "ubl"
        || payment_words.iter().any(|w| subj_l.contains(w))
    {
        return "payments";
    }

    // 2. Social Networks & Communities
    let social_domains = [
        "instagram.com",
        "facebookmail.com",
        "linkedin.com",
        "x.com",
        "twitter.com",
        "tiktok.com",
        "pinterest.com",
        "redditmail.com",
        "youtube.com",
        "discord.com",
        "chess.com",
        "quora.com",
    ];
    if social_domains.iter().any(|d| email_l.ends_with(d)) {
        return "social";
    }

    // 3. Promotions, Deals & Marketing Newsletters (conservative so real business emails stay in Primary)
    let promo_prefixes = [
        "marketing@",
        "promo@",
        "promotions@",
        "offers@",
        "deals@",
        "newsletter@",
        "news@",
        "digest@",
    ];
    let promo_domains = [
        "mailchimp.com",
        "beehiiv.com",
        "substack.com",
        "convertkit.com",
        "klaviyo.com",
        "sendgrid.net",
        "grammarly.com",
        "medium.com",
        "clickup.com",
        "fundingpips.com",
        "maventrading.com",
        "easyfunded.com",
        "fundednext.com",
        "the5ers.com",
        "ftmo.com",
        "canva.com",
        "figma.com",
        "notion.so",
    ];
    let promo_words = [
        "% off",
        "discount",
        "limited time",
        "offer",
        "webinar",
        "register now",
        "black friday",
        "cyber monday",
        "free trial",
        "upgrade now",
        "newsletter",
        "weekly digest",
        "unsubscribe",
        "view in browser",
        "code:",
        "promo code",
        "1-step",
        "2-step",
        "for just $",
        "your #1",
        "edge this week",
        "next chapter starts",
    ];
    if promo_prefixes.iter().any(|p| email_l.starts_with(p))
        || promo_domains.iter().any(|d| email_l.ends_with(d))
        || name_l.ends_with(" team")
        || name_l.contains("insights")
        || promo_words.iter().any(|w| combined.contains(w))
    {
        return "promotions";
    }

    // 4. Updates (Security alerts, OTPs, Reports, Monitoring, System notices)
    let update_prefixes = [
        "noreply@",
        "no-reply@",
        "notifications@",
        "notify@",
        "updates@",
        "automated@",
        "donotreply@",
        "alerts@",
        "mailer@",
        "security@",
        "sc-noreply@",
        "support@",
        "status@",
    ];
    let update_words = [
        "security alert",
        "verification code",
        "verify your",
        "password reset",
        "two-factor",
        "2fa",
        "otp",
        "account was recovered",
        "search console",
        "search performance",
        "uptime report",
        "weekly report",
        "monthly report",
        "shipment",
        "delivery",
        "status update",
        "ticket #",
    ];
    if update_prefixes.iter().any(|p| email_l.starts_with(p))
        || name_l.contains("search console")
        || name_l.contains("uptimerobot")
        || update_words.iter().any(|w| subj_l.contains(w))
    {
        return "updates";
    }

    if has_unsubscribe {
        return "promotions";
    }

    // 5. Primary (real human emails, clients, partners)
    "primary"
}

impl VaultDb {
    pub fn set_message_unsubscribe_meta(
        &self,
        message_id: &str,
        from_email: &str,
        subject: &str,
        unsub_url: &str,
        unsub_mailto: &str,
    ) {
        if unsub_url.is_empty() && unsub_mailto.is_empty() {
            return;
        }
        let conn = self.conn.lock().unwrap();
        let is_vip: bool = conn
            .query_row(
                "SELECT 1 FROM vip_senders WHERE email = ?",
                params![from_email.trim().to_lowercase()],
                |_| Ok(true),
            )
            .optional()
            .ok()
            .flatten()
            .unwrap_or(false);
        let cat = classify_message_category(from_email, subject, true, is_vip);
        let _ = conn.execute(
            "UPDATE messages SET unsubscribe_url = ?, unsubscribe_mailto = ?, category = ? WHERE id = ?",
            params![unsub_url, unsub_mailto, cat, message_id],
        );
    }

    pub fn toggle_vip_sender(&self, email: &str) -> Result<bool, String> {
        let norm = email.trim().to_lowercase();
        if norm.is_empty() {
            return Err("Invalid sender email".to_string());
        }
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row("SELECT 1 FROM vip_senders WHERE email = ?", params![&norm], |_| Ok(true))
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(false);
        if exists {
            conn.execute("DELETE FROM vip_senders WHERE email = ?", params![&norm])
                .map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            let now = chrono::Utc::now().timestamp_millis();
            conn.execute(
                "INSERT OR REPLACE INTO vip_senders (email, created_at) VALUES (?, ?)",
                params![&norm, now],
            )
            .map_err(|e| e.to_string())?;
            let _ = conn.execute(
                "UPDATE messages SET category = 'primary' WHERE LOWER(from_email) = ?",
                params![&norm],
            );
            Ok(true)
        }
    }

    pub fn set_message_category(&self, message_ids: &[String], category: &str) -> Result<(), String> {
        if !matches!(category, "primary" | "payments" | "updates" | "promotions" | "social") {
            return Err("Invalid category".to_string());
        }
        let conn = self.conn.lock().unwrap();
        for id in message_ids {
            let _ = conn.execute("UPDATE messages SET category = ? WHERE id = ?", params![category, id]);
        }
        Ok(())
    }

    pub fn existing_remote_uids(
        &self,
        account_id: &str,
        remote_path: &str,
    ) -> std::collections::HashSet<u32> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT remote_uid FROM messages WHERE account_id = ? AND remote_path = ? AND remote_uid > 0",
        ) {
            Ok(s) => s,
            Err(_) => return std::collections::HashSet::new(),
        };
        stmt.query_map(params![account_id, remote_path], |r| r.get::<_, i64>(0))
            .ok()
            .map(|it| it.flatten().filter_map(|u| u32::try_from(u).ok()).collect())
            .unwrap_or_default()
    }

    pub fn sync_gmail_categories_by_uids(
        &self,
        account_id: &str,
        remote_path: &str,
        uids: &[u32],
        category: &str,
    ) {
        if uids.is_empty() {
            return;
        }
        let mut conn = self.conn.lock().unwrap();
        let Ok(tx) = conn.transaction() else {
            return;
        };
        for uid in uids {
            // Preserve user VIPs and explicit Payments classification when applying Gmail Primary/Updates
            if category == "updates" || category == "primary" {
                let _ = tx.execute(
                    "UPDATE messages SET category = ?
                     WHERE account_id = ? AND remote_path = ? AND remote_uid = ?
                       AND category != 'payments'
                       AND NOT EXISTS(SELECT 1 FROM vip_senders v WHERE v.email = LOWER(messages.from_email))",
                    params![category, account_id, remote_path, *uid as i64],
                );
            } else {
                let _ = tx.execute(
                    "UPDATE messages SET category = ?
                     WHERE account_id = ? AND remote_path = ? AND remote_uid = ?
                       AND NOT EXISTS(SELECT 1 FROM vip_senders v WHERE v.email = LOWER(messages.from_email))",
                    params![category, account_id, remote_path, *uid as i64],
                );
            }
        }
        let _ = tx.commit();
    }

    // --- Follow-Up Radar ---
    pub fn create_follow_up(
        &self,
        account_id: &str,
        thread_key: &str,
        subject: &str,
        recipient: &str,
        remind_after_days: i64,
    ) -> Result<FollowUpItem, String> {
        let now = chrono::Utc::now().timestamp_millis();
        let remind_at = now + remind_after_days.max(1) * 86_400_000;
        let id = Uuid::new_v4().to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO follow_ups (id, account_id, thread_key, subject, recipient, remind_at, status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)",
            params![&id, account_id, thread_key, subject, recipient, remind_at, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(FollowUpItem {
            id,
            account_id: account_id.to_string(),
            thread_key: thread_key.to_string(),
            subject: subject.to_string(),
            recipient: recipient.to_string(),
            remind_at,
            status: "pending".to_string(),
            created_at: now,
        })
    }

    pub fn list_follow_ups(&self) -> Vec<FollowUpItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, account_id, thread_key, subject, recipient, remind_at, status, created_at
             FROM follow_ups WHERE status IN ('pending', 'due') ORDER BY remind_at ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(FollowUpItem {
                id: r.get(0)?,
                account_id: r.get(1)?,
                thread_key: r.get(2)?,
                subject: r.get(3)?,
                recipient: r.get(4)?,
                remind_at: r.get(5)?,
                status: r.get(6)?,
                created_at: r.get(7)?,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn cancel_follow_up(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM follow_ups WHERE id = ?", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn process_due_follow_ups(&self, now_ms: i64) -> Vec<FollowUpItem> {
        let conn = self.conn.lock().unwrap();
        let due: Vec<FollowUpItem> = {
            let mut stmt = match conn.prepare(
                "SELECT id, account_id, thread_key, subject, recipient, remind_at, status, created_at
                 FROM follow_ups WHERE status = 'pending' AND remind_at <= ?",
            ) {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };
            stmt.query_map(params![now_ms], |r| {
                Ok(FollowUpItem {
                    id: r.get(0)?,
                    account_id: r.get(1)?,
                    thread_key: r.get(2)?,
                    subject: r.get(3)?,
                    recipient: r.get(4)?,
                    remind_at: r.get(5)?,
                    status: r.get(6)?,
                    created_at: r.get(7)?,
                })
            })
            .ok()
            .map(|it| it.flatten().collect())
            .unwrap_or_default()
        };

        let mut triggered = Vec::new();
        for item in due {
            // Check if recipient replied since follow-up was created
            let acc_email: String = conn
                .query_row("SELECT email FROM accounts WHERE id = ?", params![&item.account_id], |r| r.get(0))
                .unwrap_or_default();
            let got_reply: bool = conn
                .query_row(
                    "SELECT 1 FROM messages WHERE thread_key = ? AND internal_date > ? AND LOWER(from_email) != LOWER(?) LIMIT 1",
                    params![&item.thread_key, item.created_at, &acc_email],
                    |_| Ok(true),
                )
                .optional()
                .ok()
                .flatten()
                .unwrap_or(false);

            if got_reply {
                let _ = conn.execute("UPDATE follow_ups SET status = 'replied' WHERE id = ?", params![&item.id]);
            } else {
                let _ = conn.execute("UPDATE follow_ups SET status = 'due' WHERE id = ?", params![&item.id]);
                // Resurface latest message in thread to top of Inbox as unread Priority
                let _ = conn.execute(
                    "UPDATE messages SET folder = 'inbox', is_unread = 1, category = 'priority', internal_date = ?
                     WHERE id = (SELECT id FROM messages WHERE thread_key = ? ORDER BY internal_date DESC LIMIT 1)",
                    params![now_ms, &item.thread_key],
                );
                triggered.push(item);
            }
        }
        triggered
    }

    // --- Slash Snippets ---
    pub fn list_snippets(&self) -> Vec<SnippetItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, shortcut, title, body, updated_at FROM snippets ORDER BY shortcut ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(SnippetItem {
                id: r.get(0)?,
                shortcut: r.get(1)?,
                title: r.get(2)?,
                body: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn upsert_snippet(&self, shortcut: &str, title: &str, body: &str) -> Result<SnippetItem, String> {
        let clean_sc = shortcut
            .trim()
            .trim_start_matches('/')
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
            .collect::<String>();
        if clean_sc.is_empty() {
            return Err("Shortcut cannot be empty".to_string());
        }
        let now = chrono::Utc::now().timestamp_millis();
        let id = Uuid::new_v4().to_string();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO snippets (id, shortcut, title, body, updated_at) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(shortcut) DO UPDATE SET title = excluded.title, body = excluded.body, updated_at = excluded.updated_at",
            params![&id, &clean_sc, title.trim(), body, now],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, shortcut, title, body, updated_at FROM snippets WHERE shortcut = ?",
            params![&clean_sc],
            |r| {
                Ok(SnippetItem {
                    id: r.get(0)?,
                    shortcut: r.get(1)?,
                    title: r.get(2)?,
                    body: r.get(3)?,
                    updated_at: r.get(4)?,
                })
            },
        )
        .map_err(|e| e.to_string())
    }

    pub fn delete_snippet(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM snippets WHERE id = ?", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    // --- Scheduled Send ---
    pub fn create_scheduled_send(
        &self,
        account_id: &str,
        payload_json: &str,
        send_at: i64,
        to_preview: &str,
        subject: &str,
    ) -> Result<ScheduledSendItem, String> {
        let now = chrono::Utc::now().timestamp_millis();
        let id = Uuid::new_v4().to_string();
        let payload_enc = encrypt_to_base64(payload_json, &format!("sched:{id}"), &self.master_key)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO scheduled_sends (id, account_id, payload_enc, send_at, to_preview, subject, status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 'pending', ?)",
            params![&id, account_id, &payload_enc, send_at, to_preview, subject, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(ScheduledSendItem {
            id,
            account_id: account_id.to_string(),
            send_at,
            to_preview: to_preview.to_string(),
            subject: subject.to_string(),
            status: "pending".to_string(),
            last_error: None,
            created_at: now,
        })
    }

    pub fn list_scheduled_sends(&self) -> Vec<ScheduledSendItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, account_id, send_at, to_preview, subject, status, last_error, created_at
             FROM scheduled_sends WHERE status IN ('pending', 'failed') ORDER BY send_at ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(ScheduledSendItem {
                id: r.get(0)?,
                account_id: r.get(1)?,
                send_at: r.get(2)?,
                to_preview: r.get(3)?,
                subject: r.get(4)?,
                status: r.get(5)?,
                last_error: r.get(6)?,
                created_at: r.get(7)?,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn cancel_scheduled_send(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM scheduled_sends WHERE id = ?", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_due_scheduled_sends(&self, now_ms: i64) -> Vec<(String, String, String)> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, account_id, payload_enc FROM scheduled_sends WHERE status = 'pending' AND send_at <= ?",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows: Vec<(String, String, String)> = stmt
            .query_map(params![now_ms], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .ok()
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        let mut out = Vec::new();
        for (id, acc_id, enc) in rows {
            if let Ok(plain) = decrypt_from_base64(&enc, &format!("sched:{id}"), &self.master_key) {
                out.push((id, acc_id, plain));
            }
        }
        out
    }

    pub fn mark_scheduled_send_status(&self, id: &str, status: &str, err: Option<&str>) {
        let conn = self.conn.lock().unwrap();
        let _ = conn.execute(
            "UPDATE scheduled_sends SET status = ?, last_error = ? WHERE id = ?",
            params![status, err, id],
        );
    }

    // --- 1-Click Encrypted Vault Backup ---
    pub fn export_vault_backup(&self) -> Result<String, String> {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
        let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
        let backup_dir = std::path::PathBuf::from(home)
            .join("Downloads")
            .join(format!("UniversalMail-Vault-Backup-{ts}"));
        std::fs::create_dir_all(&backup_dir).map_err(|e| e.to_string())?;

        let db_dest = backup_dir.join("UniversalMail.sqlite");
        let escaped = db_dest.to_string_lossy().replace('\'', "''");
        {
            let conn = self.conn.lock().unwrap();
            conn.execute(&format!("VACUUM INTO '{escaped}'"), [])
                .map_err(|e| format!("SQLite backup failed: {e}"))?;
        }

        // Copy DPAPI-sealed master key alongside the encrypted SQLite snapshot
        if let Ok((root, _, _, _)) = ensure_vault_directories(None) {
            let key_src = root.join("master.key.dpapi");
            if key_src.exists() {
                let _ = std::fs::copy(&key_src, backup_dir.join("master.key.dpapi"));
            }
        }

        Ok(backup_dir.to_string_lossy().to_string())
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelItem {
    pub id: String,
    pub name: String,
    pub color: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailRuleItem {
    pub id: String,
    pub name: String,
    pub match_field: String,
    pub match_value: String,
    pub action_category: String,
    pub action_label_id: String,
    pub action_archive: bool,
    pub action_mark_read: bool,
    pub enabled: bool,
}

impl VaultDb {
    pub fn list_labels(&self) -> Vec<LabelItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT l.id, l.name, l.color, COUNT(ml.message_id) AS cnt
             FROM labels l
             LEFT JOIN message_labels ml ON ml.label_id = l.id
             GROUP BY l.id
             ORDER BY l.name ASC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(LabelItem {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
                count: r.get(3)?,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn create_label(&self, name: &str, color: &str) -> Result<LabelItem, String> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Label name is required".to_string());
        }
        let col = if color.trim().starts_with('#') {
            color.trim()
        } else {
            "#CFA867"
        };
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO labels (id, name, color, created_at) VALUES (?, ?, ?, ?)
             ON CONFLICT(name) DO UPDATE SET color = excluded.color",
            params![&id, clean, col, now],
        )
        .map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT id, name, color FROM labels WHERE name = ?",
            params![clean],
            |r| {
                Ok(LabelItem {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    count: 0,
                })
            },
        )
        .map_err(|e| e.to_string())
    }

    pub fn delete_label(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM labels WHERE id = ?", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn toggle_message_label(&self, message_id: &str, label_id: &str) -> Result<bool, String> {
        let conn = self.conn.lock().unwrap();
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM message_labels WHERE message_id = ? AND label_id = ?",
                params![message_id, label_id],
                |_| Ok(true),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .unwrap_or(false);
        if exists {
            conn.execute(
                "DELETE FROM message_labels WHERE message_id = ? AND label_id = ?",
                params![message_id, label_id],
            )
            .map_err(|e| e.to_string())?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT OR IGNORE INTO message_labels (message_id, label_id) VALUES (?, ?)",
                params![message_id, label_id],
            )
            .map_err(|e| e.to_string())?;
            Ok(true)
        }
    }

    pub fn get_message_label_ids(&self, message_id: &str) -> Vec<String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare("SELECT label_id FROM message_labels WHERE message_id = ?") {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map(params![message_id], |r| r.get(0))
            .ok()
            .map(|it| it.flatten().collect())
            .unwrap_or_default()
    }

    pub fn list_rules(&self) -> Vec<MailRuleItem> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = match conn.prepare(
            "SELECT id, name, match_field, match_value, action_category, action_label_id,
                    action_archive, action_mark_read, enabled
             FROM mail_rules ORDER BY created_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        stmt.query_map([], |r| {
            Ok(MailRuleItem {
                id: r.get(0)?,
                name: r.get(1)?,
                match_field: r.get(2)?,
                match_value: r.get(3)?,
                action_category: r.get(4)?,
                action_label_id: r.get(5)?,
                action_archive: r.get::<_, i64>(6)? == 1,
                action_mark_read: r.get::<_, i64>(7)? == 1,
                enabled: r.get::<_, i64>(8)? == 1,
            })
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    }

    pub fn create_rule(
        &self,
        name: &str,
        match_field: &str,
        match_value: &str,
        action_category: &str,
        action_label_id: &str,
        action_archive: bool,
        action_mark_read: bool,
    ) -> Result<MailRuleItem, String> {
        let val = match_value.trim().to_lowercase();
        if val.is_empty() {
            return Err("Match value is required".to_string());
        }
        let field = match match_field {
            "from" | "subject" | "domain" => match_field,
            _ => "from",
        };
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();
        let rule_name = if name.trim().is_empty() {
            format!("{field}: {val}")
        } else {
            name.trim().to_string()
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO mail_rules (id, name, match_field, match_value, action_category, action_label_id, action_archive, action_mark_read, enabled, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?)",
            params![
                &id,
                &rule_name,
                field,
                &val,
                action_category.trim(),
                action_label_id.trim(),
                if action_archive { 1 } else { 0 },
                if action_mark_read { 1 } else { 0 },
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(MailRuleItem {
            id,
            name: rule_name,
            match_field: field.to_string(),
            match_value: val,
            action_category: action_category.trim().to_string(),
            action_label_id: action_label_id.trim().to_string(),
            action_archive,
            action_mark_read,
            enabled: true,
        })
    }

    pub fn delete_rule(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM mail_rules WHERE id = ?", params![id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn apply_rules_to_all_messages(&self) -> Result<usize, String> {
        let rules = self.list_rules();
        if rules.is_empty() {
            return Ok(0);
        }
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, from_email, subject FROM messages")
            .map_err(|e| e.to_string())?;
        let msgs: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .flatten()
            .collect();
        drop(stmt);

        let mut affected = 0usize;
        for (mid, from_email, subject) in msgs {
            let fl = from_email.to_lowercase();
            let sl = subject.to_lowercase();
            for r in &rules {
                if !r.enabled {
                    continue;
                }
                let matched = match r.match_field.as_str() {
                    "subject" => sl.contains(&r.match_value),
                    "domain" => fl.ends_with(&r.match_value) || fl.contains(&format!("@{}", r.match_value)),
                    _ => fl.contains(&r.match_value),
                };
                if !matched {
                    continue;
                }
                affected += 1;
                if matches!(
                    r.action_category.as_str(),
                    "primary" | "payments" | "updates" | "promotions" | "social"
                ) {
                    let _ = conn.execute(
                        "UPDATE messages SET category = ? WHERE id = ?",
                        params![&r.action_category, &mid],
                    );
                }
                if !r.action_label_id.is_empty() {
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO message_labels (message_id, label_id) VALUES (?, ?)",
                        params![&mid, &r.action_label_id],
                    );
                }
                if r.action_archive {
                    let _ = conn.execute("UPDATE messages SET folder = 'archive' WHERE id = ?", params![&mid]);
                }
                if r.action_mark_read {
                    let _ = conn.execute("UPDATE messages SET is_unread = 0 WHERE id = ?", params![&mid]);
                }
            }
        }
        Ok(affected)
    }
}
