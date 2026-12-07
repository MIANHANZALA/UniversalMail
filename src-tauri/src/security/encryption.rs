use crate::core::errors::{AppError, AppResult};
use keyring::Entry;
use rand::RngCore;

const SERVICE_NAME: &str = "UniversalMail";
const DB_KEY_ACCOUNT: &str = "db_master_key";

/// Retrieves or generates the 256-bit SQLCipher master key stored in Windows Credential Manager.
/// Never logs or persists this key in SQLite or plaintext config files.
pub fn get_or_create_database_key() -> AppResult<String> {
    let entry = Entry::new(SERVICE_NAME, DB_KEY_ACCOUNT)
        .map_err(|e| AppError::SecurityViolation(format!("Credential Manager init failed: {e}")))?;

    match entry.get_password() {
        Ok(key) if key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit()) => Ok(key),
        Ok(_) => Err(AppError::SecurityViolation(
            "Stored database master key failed integrity format check".into(),
        )),
        Err(keyring::Error::NoEntry) => {
            let mut bytes = [0u8; 32];
            rand::rngs::OsRng.fill_bytes(&mut bytes);
            let hex_key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            entry.set_password(&hex_key).map_err(|e| {
                AppError::SecurityViolation(format!(
                    "Failed to persist database key in Credential Manager: {e}"
                ))
            })?;
            Ok(hex_key)
        }
        Err(e) => Err(AppError::SecurityViolation(format!(
            "Failed to read database master key: {e}"
        ))),
    }
}
