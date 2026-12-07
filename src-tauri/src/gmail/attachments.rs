use crate::core::errors::{AppError, AppResult};
use crate::gmail::client::GmailClient;
use crate::security::attachment_validation::{safe_attachment_path, validate_attachment_size};
use base64::{
    engine::general_purpose::URL_SAFE, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmailAttachmentBodyResponse {
    #[serde(default)]
    pub size: i64,
    pub data: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedAttachmentResult {
    pub local_path: String,
    pub size_bytes: usize,
    pub sha256: String,
}

pub async fn download_attachment(
    client: &GmailClient,
    access_token: &str,
    attachments_root: &Path,
    account_id: &str,
    gmail_message_id: &str,
    gmail_attachment_id: &str,
    local_attachment_id: &str,
) -> AppResult<DownloadedAttachmentResult> {
    let path = format!("/messages/{gmail_message_id}/attachments/{gmail_attachment_id}");
    let body: GmailAttachmentBodyResponse = client.get_json(access_token, &path).await?;

    let b64 = body.data.ok_or_else(|| AppError::GmailApi {
        status: 404,
        message: "Attachment payload empty".into(),
    })?;

    let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    let bytes = URL_SAFE_NO_PAD
        .decode(&cleaned)
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .map_err(|e| AppError::Validation(format!("Invalid attachment base64 payload: {e}")))?;

    validate_attachment_size(bytes.len() as u64)?;

    let dest = safe_attachment_path(attachments_root, account_id, local_attachment_id)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&dest, &bytes)?;

    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let sha256: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    Ok(DownloadedAttachmentResult {
        local_path: dest.display().to_string(),
        size_bytes: bytes.len(),
        sha256,
    })
}
