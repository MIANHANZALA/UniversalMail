use crate::core::errors::{AppError, AppResult};
use crate::gmail::client::GmailClient;
use crate::security::attachment_validation::{
    decrypt_attachment_bytes, encrypt_attachment_bytes, safe_attachment_path,
    validate_attachment_size, validate_mime_type,
};
use crate::security::encryption::get_or_create_attachment_cache_key;
use base64::{
    engine::general_purpose::URL_SAFE, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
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

#[derive(Debug, Clone, Serialize)]
pub struct SavedAttachmentResult {
    pub saved_path: Option<String>,
    pub size_bytes: usize,
    pub sha256: String,
    pub cancelled: bool,
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub async fn fetch_and_validate_attachment(
    client: &GmailClient,
    access_token: &str,
    gmail_message_id: &str,
    gmail_attachment_id: &str,
    mime_type: &str,
) -> AppResult<Vec<u8>> {
    validate_mime_type(mime_type)?;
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
    Ok(bytes)
}

/// Writes validated attachment bytes to a user-selected Save As destination path.
pub fn save_attachment_to_path(bytes: &[u8], dest: &Path) -> AppResult<(usize, String)> {
    validate_attachment_size(bytes.len() as u64)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::File::create(dest)?;
    for chunk in bytes.chunks(64 * 1024) {
        file.write_all(chunk)?;
    }
    file.flush()?;
    Ok((bytes.len(), sha256_hex(bytes)))
}

/// Stores an attachment in the application-controlled cache encrypted with AES-256-GCM.
pub fn cache_attachment_encrypted_with_key(
    attachments_root: &Path,
    account_id: &str,
    local_attachment_id: &str,
    bytes: &[u8],
    key: &[u8; 32],
) -> AppResult<DownloadedAttachmentResult> {
    validate_attachment_size(bytes.len() as u64)?;
    let dest = safe_attachment_path(attachments_root, account_id, local_attachment_id)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let encrypted = encrypt_attachment_bytes(bytes, key)?;
    std::fs::write(&dest, &encrypted)?;

    Ok(DownloadedAttachmentResult {
        local_path: dest.display().to_string(),
        size_bytes: bytes.len(),
        sha256: sha256_hex(bytes),
    })
}

/// Reads and decrypts a cached encrypted attachment.
pub fn read_cached_attachment_with_key(path: &Path, key: &[u8; 32]) -> AppResult<Vec<u8>> {
    let blob = std::fs::read(path)?;
    decrypt_attachment_bytes(&blob, key)
}

/// Removes all temporary encrypted attachment cache files (called on clean shutdown).
pub fn cleanup_attachment_cache(attachments_root: &Path) -> AppResult<()> {
    if attachments_root.exists() {
        for entry in std::fs::read_dir(attachments_root)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    Ok(())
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
    let bytes = fetch_and_validate_attachment(
        client,
        access_token,
        gmail_message_id,
        gmail_attachment_id,
        "application/octet-stream",
    )
    .await?;

    let key = get_or_create_attachment_cache_key()?;
    cache_attachment_encrypted_with_key(
        attachments_root,
        account_id,
        local_attachment_id,
        &bytes,
        &key,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn save_as_and_encrypted_cache_and_cleanup_work() {
        let dir = tempdir().unwrap();
        let save_dest = dir.path().join("user_docs").join("report.pdf");
        let payload = b"%PDF-1.4 test attachment content";

        let (sz, hash) = save_attachment_to_path(payload, &save_dest).unwrap();
        assert_eq!(sz, payload.len());
        assert_eq!(hash.len(), 64);
        assert_eq!(std::fs::read(&save_dest).unwrap(), payload);

        let cache_root = dir.path().join("cache");
        let key = [0x11u8; 32];
        let cached =
            cache_attachment_encrypted_with_key(&cache_root, "acc-1", "att-1", payload, &key)
                .unwrap();
        let cached_path = Path::new(&cached.local_path);
        assert!(cached_path.extension().and_then(|e| e.to_str()) == Some("enc"));
        assert_ne!(std::fs::read(cached_path).unwrap(), payload);

        let decrypted = read_cached_attachment_with_key(cached_path, &key).unwrap();
        assert_eq!(decrypted, payload);

        cleanup_attachment_cache(&cache_root).unwrap();
        assert!(!cached_path.exists());
    }
}
