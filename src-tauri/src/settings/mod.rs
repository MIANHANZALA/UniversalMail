use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    #[serde(default = "default_sync_profile")]
    pub sync_profile: String,
    pub default_sync_interval_secs: u64,
    pub max_sync_concurrency: usize,
    #[serde(default = "default_true")]
    pub background_sync_enabled: bool,
    #[serde(default = "default_true")]
    pub auto_retry_enabled: bool,
    pub block_remote_images: bool,
    pub desktop_notifications: bool,
    pub compact_density: bool,
    pub confirm_before_delete: bool,
    #[serde(default)]
    pub signature: String,
    #[serde(default = "default_reply_mode")]
    pub default_reply_mode: String,
    #[serde(default)]
    pub default_send_account_id: Option<String>,
}

fn default_sync_profile() -> String {
    "fast".to_string()
}

fn default_true() -> bool {
    true
}

fn default_reply_mode() -> String {
    "reply".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            sync_profile: default_sync_profile(),
            default_sync_interval_secs: 5,
            max_sync_concurrency: 4,
            background_sync_enabled: true,
            auto_retry_enabled: true,
            block_remote_images: true,
            desktop_notifications: true,
            compact_density: false,
            confirm_before_delete: true,
            signature: String::new(),
            default_reply_mode: default_reply_mode(),
            default_send_account_id: None,
        }
    }
}
