use crate::database::models::EmailDto;
use serde::Serialize;

pub const EVENT_ACCOUNT_UPDATED: &str = "universalmail://account-updated";
pub const EVENT_ACCOUNT_REMOVED: &str = "universalmail://account-removed";
pub const EVENT_SYNC_PROGRESS: &str = "universalmail://sync-progress";
pub const EVENT_SYNC_DELTA: &str = "universalmail://sync-delta";
pub const EVENT_NEW_MAIL: &str = "universalmail://new-mail";
pub const EVENT_SNOOZE_WOKE: &str = "universalmail://snooze-woke";

#[derive(Debug, Clone, Serialize)]
pub struct RemoveAccountResult {
    pub account_id: String,
    pub removed: bool,
    pub google_revoked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncProgressEvent {
    pub account_id: String,
    pub status: String,
    pub synced_messages: u32,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncDeltaEvent {
    pub account_id: String,
    pub upserted_emails: Vec<EmailDto>,
    pub deleted_email_ids: Vec<String>,
    pub unread_count: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewMailEvent {
    pub account_id: String,
    pub account_label: String,
    pub email_id: String,
    pub from_name: String,
    pub subject: String,
}
