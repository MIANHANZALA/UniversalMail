use crate::core::errors::AppResult;
use crate::gmail::client::GmailClient;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailProfile {
    pub email_address: String,
    pub messages_total: u64,
    pub threads_total: u64,
    pub history_id: String,
}

pub async fn fetch_profile(client: &GmailClient, access_token: &str) -> AppResult<GmailProfile> {
    client.get_json(access_token, "/profile").await
}
