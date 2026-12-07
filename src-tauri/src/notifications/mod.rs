use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: String,
    pub account_id: String,
    pub account_label: String,
    pub title: String,
    pub body: String,
    pub timestamp: String,
    pub read: bool,
}
