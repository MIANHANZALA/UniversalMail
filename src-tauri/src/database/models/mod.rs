use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentDto {
    pub id: String,
    pub gmail_attachment_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub is_inline: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailDto {
    pub id: String,
    pub gmail_message_id: String,
    pub account_id: String,
    pub thread_id: String,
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
    pub folder: String,
    pub label_ids: Vec<String>,
    pub attachments: Vec<AttachmentDto>,
    pub internal_date: i64,
    pub size_estimate: i64,
    #[serde(default = "default_true")]
    pub body_loaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailBodyDto {
    pub id: String,
    pub body_text: String,
    pub body_html_sanitized: String,
    pub has_remote_images: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LabelDto {
    pub id: String,
    pub account_id: String,
    pub gmail_label_id: String,
    pub name: String,
    pub label_type: String,
    pub color: String,
    pub unread_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContactDto {
    pub email: String,
    pub display_name: String,
    pub interaction_count: i64,
}

#[derive(Debug, Clone, Default)]
pub struct SyncStateRecord {
    pub account_id: String,
    pub last_history_id: Option<String>,
    pub initial_sync_complete: bool,
    pub next_page_token: Option<String>,
    pub last_sync_started_at: Option<String>,
    pub last_sync_completed_at: Option<String>,
    pub consecutive_failures: i64,
    pub next_retry_at: Option<i64>,
    pub is_paused: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EmailPageDto {
    pub emails: Vec<EmailDto>,
    pub has_more: bool,
    pub next_cursor_date: Option<i64>,
    pub next_cursor_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnoozedEmailDto {
    pub email_id: String,
    pub account_id: String,
    pub wake_at_utc: i64,
    pub original_labels: Vec<String>,
    pub was_unread: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountSyncDiagnosticsDto {
    pub account_id: String,
    pub email: String,
    pub custom_label: String,
    pub status: String,
    pub unread_count: u32,
    pub last_history_id: Option<String>,
    pub last_sync_completed_at: Option<String>,
    pub consecutive_failures: i64,
    pub next_retry_at: Option<i64>,
    pub last_error: Option<String>,
}
