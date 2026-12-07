use crate::core::errors::{AppError, AppResult};
use keyring::Entry;
use rand::RngCore;

const SERVICE_NAME: &str = "UniversalMail";
const DB_KEY_ACCOUNT: &str = "db_master_key";
const ATTACHMENT_KEY_ACCOUNT: &str = "attachment_cache_key";

/// Retrieves or generates a 256-bit key stored in Windows Credential Manager.
fn get_or_create_256bit_hex_key(entry_name: &str) -> AppResult<String> {
    let entry = Entry::new(SERVICE_NAME, entry_name)
        .map_err(|e| AppError::SecurityViolation(format!("Credential Manager init failed: {e}")))?;

    match entry.get_password() {
        Ok(key) if key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit()) => Ok(key),
        Ok(_) => Err(AppError::SecurityViolation(format!(
            "Stored key '{entry_name}' failed integrity format check"
        ))),
        Err(keyring::Error::NoEntry) => {
            let mut bytes = [0u8; 32];
            rand::rngs::OsRng.fill_bytes(&mut bytes);
            let hex_key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            entry.set_password(&hex_key).map_err(|e| {
                AppError::SecurityViolation(format!(
                    "Failed to persist key '{entry_name}' in Credential Manager: {e}"
                ))
            })?;
            Ok(hex_key)
        }
        Err(e) => Err(AppError::SecurityViolation(format!(
            "Failed to read key '{entry_name}': {e}"
        ))),
    }
}

/// Retrieves or generates the 256-bit SQLCipher master key stored in Windows Credential Manager.
/// Never logs or persists this key in SQLite or plaintext config files.
pub fn get_or_create_database_key() -> AppResult<String> {
    get_or_create_256bit_hex_key(DB_KEY_ACCOUNT)
}

/// Retrieves or generates the 256-bit AES-GCM attachment cache key stored in Windows Credential Manager.
pub fn get_or_create_attachment_cache_key() -> AppResult<[u8; 32]> {
    let hex_key = get_or_create_256bit_hex_key(ATTACHMENT_KEY_ACCOUNT)?;
    let mut out = [0u8; 32];
    for (i, chunk) in hex_key.as_bytes().chunks_exact(2).enumerate() {
        let s = std::str::from_utf8(chunk)
            .map_err(|_| AppError::SecurityViolation("Invalid hex key".into()))?;
        out[i] = u8::from_str_radix(s, 16)
            .map_err(|_| AppError::SecurityViolation("Invalid hex byte".into()))?;
    }
    Ok(out)
}
