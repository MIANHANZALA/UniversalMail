use crate::core::errors::AppResult;
use crate::gmail::client::GmailClient;
use crate::security::attachment_validation::sanitize_filename;
use crate::security::html_sanitization::sanitize_email_html;
use base64::{
    engine::general_purpose::URL_SAFE, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailMessageRef {
    pub id: String,
    pub thread_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListMessagesResponse {
    #[serde(default)]
    pub messages: Vec<GmailMessageRef>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailHeader {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailBody {
    pub attachment_id: Option<String>,
    #[serde(default)]
    pub size: i64,
    pub data: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailMessagePart {
    pub part_id: Option<String>,
    pub mime_type: Option<String>,
    pub filename: Option<String>,
    #[serde(default)]
    pub headers: Vec<GmailHeader>,
    pub body: Option<GmailBody>,
    #[serde(default)]
    pub parts: Vec<GmailMessagePart>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailMessageFull {
    pub id: String,
    pub thread_id: String,
    #[serde(default)]
    pub label_ids: Vec<String>,
    #[serde(default)]
    pub snippet: String,
    pub payload: Option<GmailMessagePart>,
    #[serde(default)]
    pub size_estimate: i64,
    pub internal_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryMessageRefWrapper {
    pub message: GmailMessageRef,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRecord {
    pub id: String,
    #[serde(default)]
    pub messages_added: Vec<HistoryMessageRefWrapper>,
    #[serde(default)]
    pub messages_deleted: Vec<HistoryMessageRefWrapper>,
    #[serde(default)]
    pub labels_added: Vec<HistoryMessageRefWrapper>,
    #[serde(default)]
    pub labels_removed: Vec<HistoryMessageRefWrapper>,
}

#[derive(Debug, Clone, Default)]
pub struct HistoryDelta {
    pub added_ids: Vec<String>,
    pub label_changed_ids: Vec<String>,
    pub deleted_ids: Vec<String>,
}

/// Deduplicates and normalizes Gmail History API records into added, label-changed, and deleted message IDs.
pub fn collect_history_delta(records: &[HistoryRecord]) -> HistoryDelta {
    use std::collections::HashSet;

    let mut added_set = HashSet::new();
    let mut changed_set = HashSet::new();
    let mut deleted_set = HashSet::new();
    let mut added_ids = Vec::new();
    let mut label_changed_ids = Vec::new();
    let mut deleted_ids = Vec::new();

    for rec in records {
        for item in &rec.messages_added {
            let id = &item.message.id;
            if added_set.insert(id.clone()) {
                added_ids.push(id.clone());
            }
        }
        for item in rec.labels_added.iter().chain(rec.labels_removed.iter()) {
            let id = &item.message.id;
            if !added_set.contains(id) && changed_set.insert(id.clone()) {
                label_changed_ids.push(id.clone());
            }
        }
        for item in &rec.messages_deleted {
            let id = &item.message.id;
            if deleted_set.insert(id.clone()) {
                deleted_ids.push(id.clone());
            }
        }
    }

    // If a message was added and then deleted within the same history window, only delete it.
    added_ids.retain(|id| !deleted_set.contains(id));
    label_changed_ids.retain(|id| !deleted_set.contains(id));

    HistoryDelta {
        added_ids,
        label_changed_ids,
        deleted_ids,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListHistoryResponse {
    #[serde(default)]
    pub history: Vec<HistoryRecord>,
    pub next_page_token: Option<String>,
    pub history_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedAttachment {
    pub gmail_attachment_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub content_id: Option<String>,
    pub is_inline: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedGmailMessage {
    pub gmail_message_id: String,
    pub gmail_thread_id: String,
    pub rfc_message_id: Option<String>,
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
    pub is_draft: bool,
    pub folder: String,
    pub label_ids: Vec<String>,
    pub attachments: Vec<ParsedAttachment>,
    pub internal_date: i64,
    pub size_estimate: i64,
}

pub async fn list_messages(
    client: &GmailClient,
    access_token: &str,
    page_token: Option<&str>,
    max_results: u32,
) -> AppResult<ListMessagesResponse> {
    let mut path = format!("/messages?maxResults={max_results}");
    if let Some(token) = page_token {
        path.push_str(&format!(
            "&pageToken={}",
            url::form_urlencoded::byte_serialize(token.as_bytes()).collect::<String>()
        ));
    }
    client.get_json(access_token, &path).await
}

pub async fn get_message(
    client: &GmailClient,
    access_token: &str,
    message_id: &str,
) -> AppResult<GmailMessageFull> {
    let path = format!("/messages/{message_id}?format=full");
    client.get_json(access_token, &path).await
}

pub async fn list_history(
    client: &GmailClient,
    access_token: &str,
    start_history_id: &str,
    page_token: Option<&str>,
) -> AppResult<ListHistoryResponse> {
    let mut path = format!(
        "/history?startHistoryId={}&historyTypes=messageAdded&historyTypes=messageDeleted&historyTypes=labelAdded&historyTypes=labelRemoved",
        url::form_urlencoded::byte_serialize(start_history_id.as_bytes()).collect::<String>()
    );
    if let Some(token) = page_token {
        path.push_str(&format!(
            "&pageToken={}",
            url::form_urlencoded::byte_serialize(token.as_bytes()).collect::<String>()
        ));
    }
    client.get_json(access_token, &path).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModifyMessageRequest {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    add_label_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    remove_label_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchModifyRequest {
    ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    add_label_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    remove_label_ids: Vec<String>,
}

pub async fn modify_message(
    client: &GmailClient,
    access_token: &str,
    gmail_message_id: &str,
    add_label_ids: Vec<String>,
    remove_label_ids: Vec<String>,
) -> AppResult<GmailMessageFull> {
    let path = format!("/messages/{gmail_message_id}/modify");
    let body = ModifyMessageRequest {
        add_label_ids,
        remove_label_ids,
    };
    client.post_json(access_token, &path, &body).await
}

pub async fn batch_modify_messages(
    client: &GmailClient,
    access_token: &str,
    gmail_message_ids: Vec<String>,
    add_label_ids: Vec<String>,
    remove_label_ids: Vec<String>,
) -> AppResult<()> {
    if gmail_message_ids.is_empty() {
        return Ok(());
    }
    let body = BatchModifyRequest {
        ids: gmail_message_ids,
        add_label_ids,
        remove_label_ids,
    };
    client
        .post_no_content(access_token, "/messages/batchModify", &body)
        .await
}

pub async fn trash_message(
    client: &GmailClient,
    access_token: &str,
    gmail_message_id: &str,
) -> AppResult<GmailMessageFull> {
    let path = format!("/messages/{gmail_message_id}/trash");
    client
        .post_json(access_token, &path, &serde_json::json!({}))
        .await
}

pub async fn untrash_message(
    client: &GmailClient,
    access_token: &str,
    gmail_message_id: &str,
) -> AppResult<GmailMessageFull> {
    let path = format!("/messages/{gmail_message_id}/untrash");
    client
        .post_json(access_token, &path, &serde_json::json!({}))
        .await
}

pub async fn delete_message_permanently(
    client: &GmailClient,
    access_token: &str,
    gmail_message_id: &str,
) -> AppResult<()> {
    let path = format!("/messages/{gmail_message_id}");
    client.delete_no_content(access_token, &path).await
}

fn decode_base64url(data: &str) -> String {
    let cleaned: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = URL_SAFE_NO_PAD
        .decode(&cleaned)
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .unwrap_or_default();
    String::from_utf8_lossy(&bytes).into_owned()
}

fn parse_from_header(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    if let (Some(lt), Some(gt)) = (trimmed.rfind('<'), trimmed.rfind('>')) {
        if lt < gt {
            let email = trimmed[lt + 1..gt].trim().to_string();
            let name = trimmed[..lt].trim().trim_matches('"').trim().to_string();
            return (if name.is_empty() { email.clone() } else { name }, email);
        }
    }
    (trimmed.to_string(), trimmed.to_string())
}

fn parse_address_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn extract_mime_parts(
    part: &GmailMessagePart,
    plain_out: &mut Option<String>,
    html_out: &mut Option<String>,
    attachments: &mut Vec<ParsedAttachment>,
) {
    let mime = part
        .mime_type
        .as_deref()
        .unwrap_or("application/octet-stream")
        .to_ascii_lowercase();
    let filename = part.filename.as_deref().unwrap_or("").trim();

    if let Some(body) = &part.body {
        if !filename.is_empty() {
            if let Some(att_id) = &body.attachment_id {
                let content_id = part
                    .headers
                    .iter()
                    .find(|h| h.name.eq_ignore_ascii_case("Content-ID"))
                    .map(|h| h.value.trim_matches(['<', '>']).to_string());
                let is_inline = part.headers.iter().any(|h| {
                    h.name.eq_ignore_ascii_case("Content-Disposition")
                        && h.value.to_ascii_lowercase().starts_with("inline")
                });
                attachments.push(ParsedAttachment {
                    gmail_attachment_id: att_id.clone(),
                    filename: sanitize_filename(filename),
                    mime_type: mime.clone(),
                    size_bytes: body.size.max(0),
                    content_id,
                    is_inline,
                });
            }
        } else if let Some(data) = &body.data {
            if mime == "text/plain" && plain_out.is_none() {
                *plain_out = Some(decode_base64url(data));
            } else if mime == "text/html" && html_out.is_none() {
                *html_out = Some(decode_base64url(data));
            }
        }
    }

    for child in &part.parts {
        extract_mime_parts(child, plain_out, html_out, attachments);
    }
}

pub fn derive_folder_from_labels(label_ids: &[String]) -> String {
    if label_ids.iter().any(|l| l == "TRASH") {
        "trash".to_string()
    } else if label_ids.iter().any(|l| l == "SPAM") {
        "spam".to_string()
    } else if label_ids.iter().any(|l| l == "DRAFT") {
        "drafts".to_string()
    } else if label_ids.iter().any(|l| l == "SENT") {
        "sent".to_string()
    } else if label_ids.iter().any(|l| l == "INBOX") {
        "inbox".to_string()
    } else {
        "archive".to_string()
    }
}

pub fn parse_gmail_message(msg: GmailMessageFull) -> ParsedGmailMessage {
    let mut from_raw = String::new();
    let mut to_raw = String::new();
    let mut cc_raw = String::new();
    let mut subject = String::new();
    let mut rfc_message_id = None;

    let mut plain_body = None;
    let mut html_body = None;
    let mut attachments = Vec::new();

    if let Some(payload) = &msg.payload {
        for h in &payload.headers {
            if h.name.eq_ignore_ascii_case("From") {
                from_raw = h.value.clone();
            } else if h.name.eq_ignore_ascii_case("To") {
                to_raw = h.value.clone();
            } else if h.name.eq_ignore_ascii_case("Cc") {
                cc_raw = h.value.clone();
            } else if h.name.eq_ignore_ascii_case("Subject") {
                subject = h.value.clone();
            } else if h.name.eq_ignore_ascii_case("Message-ID") {
                rfc_message_id = Some(h.value.clone());
            }
        }
        extract_mime_parts(payload, &mut plain_body, &mut html_body, &mut attachments);
    }

    let (from_name, from_email) = parse_from_header(&from_raw);
    let body_text = plain_body.unwrap_or_else(|| msg.snippet.clone());
    let raw_html = html_body.unwrap_or_else(|| {
        let escaped = body_text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\n', "<br/>");
        format!("<p>{escaped}</p>")
    });
    let sanitized = sanitize_email_html(&raw_html, false);

    let is_unread = msg.label_ids.iter().any(|l| l == "UNREAD");
    let is_starred = msg.label_ids.iter().any(|l| l == "STARRED");
    let is_draft = msg.label_ids.iter().any(|l| l == "DRAFT");
    let folder = derive_folder_from_labels(&msg.label_ids);
    let internal_date = msg
        .internal_date
        .as_deref()
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());

    ParsedGmailMessage {
        gmail_message_id: msg.id,
        gmail_thread_id: msg.thread_id,
        rfc_message_id,
        from_name,
        from_email,
        to: parse_address_list(&to_raw),
        cc: parse_address_list(&cc_raw),
        subject: if subject.is_empty() {
            "(no subject)".to_string()
        } else {
            subject
        },
        snippet: msg.snippet,
        body_text,
        body_html_sanitized: sanitized.html,
        has_remote_images: sanitized.blocked_remote_images,
        is_unread,
        is_starred,
        is_draft,
        folder,
        label_ids: msg.label_ids,
        attachments,
        internal_date,
        size_estimate: msg.size_estimate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn modifies_and_trashes_message_via_gmail_api() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            for _ in 0..2 {
                if let Ok((mut stream, _)) = listener.accept().await {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let body = if req.contains("/modify") {
                        r#"{"id":"m1","threadId":"t1","labelIds":["INBOX","STARRED"],"snippet":"ok"}"#
                    } else {
                        r#"{"id":"m1","threadId":"t1","labelIds":["TRASH"],"snippet":"ok"}"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    let _ = stream.shutdown().await;
                }
            }
        });

        let client = GmailClient::with_base_url(format!("http://127.0.0.1:{}", addr.port()));
        let modified = modify_message(
            &client,
            "tok",
            "m1",
            vec!["STARRED".into()],
            vec!["UNREAD".into()],
        )
        .await
        .unwrap();
        assert!(modified.label_ids.contains(&"STARRED".to_string()));

        let trashed = trash_message(&client, "tok", "m1").await.unwrap();
        assert!(trashed.label_ids.contains(&"TRASH".to_string()));
    }
}
