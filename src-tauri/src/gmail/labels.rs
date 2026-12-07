use crate::core::errors::AppResult;
use crate::gmail::client::GmailClient;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailLabelColor {
    pub text_color: Option<String>,
    pub background_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailLabel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub label_type: Option<String>,
    pub messages_total: Option<i64>,
    pub messages_unread: Option<i64>,
    pub color: Option<GmailLabelColor>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListLabelsResponse {
    #[serde(default)]
    pub labels: Vec<GmailLabel>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateLabelPayload {
    name: String,
    label_list_visibility: &'static str,
    message_list_visibility: &'static str,
}

pub async fn list_labels(client: &GmailClient, access_token: &str) -> AppResult<Vec<GmailLabel>> {
    let resp: ListLabelsResponse = client.get_json(access_token, "/labels").await?;
    Ok(resp.labels)
}

pub async fn create_label(
    client: &GmailClient,
    access_token: &str,
    name: &str,
) -> AppResult<GmailLabel> {
    let payload = CreateLabelPayload {
        name: name.trim().to_string(),
        label_list_visibility: "labelShow",
        message_list_visibility: "show",
    };
    client.post_json(access_token, "/labels", &payload).await
}
