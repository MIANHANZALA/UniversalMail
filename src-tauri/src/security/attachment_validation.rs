use crate::core::errors::{AppError, AppResult};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use rand::RngCore;
use std::path::{Path, PathBuf};

pub const MAX_ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024; // Gmail 25 MB limit
const NONCE_LEN: usize = 12;

const WINDOWS_RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Sanitizes an untrusted attachment filename to prevent path traversal and OS reserved names.
pub fn sanitize_filename(raw: &str) -> String {
    let base = raw
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("attachment")
        .trim();

    let cleaned: String = base
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .collect();

    let cleaned = cleaned.trim_matches('.').trim();
    if cleaned.is_empty() {
        return "attachment.bin".to_string();
    }

    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    if WINDOWS_RESERVED.contains(&stem.as_str()) {
        return format!("file_{cleaned}");
    }

    cleaned.chars().take(180).collect()
}

pub fn validate_attachment_size(size_bytes: u64) -> AppResult<()> {
    if size_bytes > MAX_ATTACHMENT_BYTES {
        return Err(AppError::Validation(format!(
            "Attachment exceeds maximum allowed size of {} bytes",
            MAX_ATTACHMENT_BYTES
        )));
    }
    Ok(())
}

/// Validates that a MIME type has a well-formed `type/subtype` structure without control characters.
pub fn validate_mime_type(mime: &str) -> AppResult<()> {
    let trimmed = mime.trim();
    if trimmed.is_empty() || trimmed.len() > 128 || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation("Invalid attachment MIME type".into()));
    }
    let Some((major, minor)) = trimmed.split_once('/') else {
        return Err(AppError::Validation(
            "Attachment MIME type must be in type/subtype format".into(),
        ));
    };
    let valid_part = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '+' | '.'))
    };
    if !valid_part(major) || !valid_part(minor) {
        return Err(AppError::Validation(
            "Attachment MIME type contains invalid characters".into(),
        ));
    }
    Ok(())
}

/// Resolves a safe encrypted cache path strictly inside `attachments_root`.
pub fn safe_attachment_path(
    attachments_root: &Path,
    account_id: &str,
    attachment_id: &str,
) -> AppResult<PathBuf> {
    let safe_acc: String = account_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let safe_att: String = attachment_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if safe_acc.is_empty() || safe_att.is_empty() {
        return Err(AppError::SecurityViolation(
            "Invalid attachment identifier".into(),
        ));
    }
    Ok(attachments_root
        .join(safe_acc)
        .join(format!("{safe_att}.enc")))
}

/// Encrypts attachment bytes with AES-256-GCM and a random 12-byte CSPRNG nonce (`nonce || ciphertext`).
pub fn encrypt_attachment_bytes(plaintext: &[u8], key: &[u8; 32]) -> AppResult<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::SecurityViolation(format!("AES-GCM init failed: {e}")))?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| AppError::SecurityViolation(format!("Attachment encryption failed: {e}")))?;
    let mut out = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts an attachment cache blob (`nonce || ciphertext`) using AES-256-GCM.
pub fn decrypt_attachment_bytes(blob: &[u8], key: &[u8; 32]) -> AppResult<Vec<u8>> {
    if blob.len() < NONCE_LEN + 16 {
        return Err(AppError::SecurityViolation(
            "Corrupted encrypted attachment cache".into(),
        ));
    }
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| AppError::SecurityViolation(format!("AES-GCM init failed: {e}")))?;
    let nonce = Nonce::from_slice(&blob[..NONCE_LEN]);
    cipher
        .decrypt(nonce, &blob[NONCE_LEN..])
        .map_err(|_| AppError::SecurityViolation("Attachment cache authentication failed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prevents_path_traversal_and_reserved_names() {
        assert_eq!(
            sanitize_filename("../../Windows/System32/cmd.exe"),
            "cmd.exe"
        );
        assert_eq!(sanitize_filename("CON.txt"), "file_CON.txt");
        assert_eq!(sanitize_filename("   ...  "), "attachment.bin");
        assert!(safe_attachment_path(Path::new("root"), "../../etc", "passwd").is_ok());
        assert!(safe_attachment_path(Path::new("root"), "///", "att").is_err());
    }

    #[test]
    fn validates_attachment_size_and_mime_types() {
        assert!(validate_attachment_size(1024).is_ok());
        assert!(validate_attachment_size(MAX_ATTACHMENT_BYTES + 1).is_err());

        assert!(validate_mime_type("application/pdf").is_ok());
        assert!(validate_mime_type(
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
        )
        .is_ok());
        assert!(validate_mime_type("").is_err());
        assert!(validate_mime_type("text").is_err());
        assert!(validate_mime_type("application/pdf\r\nEvil").is_err());
    }

    #[test]
    fn encrypts_and_decrypts_attachment_cache_and_rejects_tampering() {
        let key = [0x42u8; 32];
        let plaintext = b"Confidential quarterly report bytes";
        let encrypted = encrypt_attachment_bytes(plaintext, &key).unwrap();
        assert_ne!(&encrypted[NONCE_LEN..], plaintext);

        let decrypted = decrypt_attachment_bytes(&encrypted, &key).unwrap();
        assert_eq!(decrypted, plaintext);

        let mut tampered = encrypted.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xFF;
        assert!(decrypt_attachment_bytes(&tampered, &key).is_err());
    }
}
