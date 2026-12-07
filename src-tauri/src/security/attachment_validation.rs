use crate::core::errors::{AppError, AppResult};
use std::path::{Path, PathBuf};

pub const MAX_ATTACHMENT_BYTES: u64 = 25 * 1024 * 1024; // Gmail 25 MB limit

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

/// Resolves a safe storage path strictly inside `attachments_root`.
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
        .join(format!("{safe_att}.bin")))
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
    }
}
