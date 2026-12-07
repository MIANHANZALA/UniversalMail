use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AccountConnectionStatus {
    Connected,
    Syncing,
    NeedsReconnect,
    Offline,
    Error,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountSummary {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub custom_label: String,
    pub color: String,
    pub avatar_url: Option<String>,
    pub tab_order: i32,
    pub status: AccountConnectionStatus,
    pub unread_count: u32,
    pub last_error: Option<String>,
    pub sync_interval_secs: u64,
    pub last_synced_at: Option<String>,
}
