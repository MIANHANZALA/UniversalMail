use crate::core::errors::AppResult;
use crate::gmail::client::GmailClient;
use crate::gmail::sending::{build_raw_mime_message, OutgoingEmailRequest, SentMessageResponse};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DraftMessageWrapper {
    raw: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct DraftPayload {
    message: DraftMessageWrapper,
}

#[derive(Debug, Serialize)]
struct SendDraftPayload {
    id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmailDraftResponse {
    pub id: String,
    pub message: Option<SentMessageResponse>,
}

pub async fn create_draft(
    client: &GmailClient,
    access_token: &str,
    req: &OutgoingEmailRequest,
) -> AppResult<GmailDraftResponse> {
    let payload = DraftPayload {
        message: DraftMessageWrapper {
            raw: build_raw_mime_message(req),
            thread_id: req.thread_id.clone(),
        },
    };
    client.post_json(access_token, "/drafts", &payload).await
}

pub async fn update_draft(
    client: &GmailClient,
    access_token: &str,
    gmail_draft_id: &str,
    req: &OutgoingEmailRequest,
) -> AppResult<GmailDraftResponse> {
    let payload = DraftPayload {
        message: DraftMessageWrapper {
            raw: build_raw_mime_message(req),
            thread_id: req.thread_id.clone(),
        },
    };
    let path = format!("/drafts/{gmail_draft_id}");
    client.put_json(access_token, &path, &payload).await
}

pub async fn delete_draft(
    client: &GmailClient,
    access_token: &str,
    gmail_draft_id: &str,
) -> AppResult<()> {
    let path = format!("/drafts/{gmail_draft_id}");
    client.delete_no_content(access_token, &path).await
}

pub async fn send_draft(
    client: &GmailClient,
    access_token: &str,
    gmail_draft_id: &str,
) -> AppResult<SentMessageResponse> {
    let payload = SendDraftPayload {
        id: gmail_draft_id.to_string(),
    };
    client
        .post_json(access_token, "/drafts/send", &payload)
        .await
}
