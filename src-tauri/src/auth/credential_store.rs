use crate::core::errors::{AppError, AppResult};
use chrono::{DateTime, Utc};
use keyring::Entry;
use serde::{Deserialize, Serialize};

const SERVICE_NAME: &str = "UniversalMail";

#[derive(Clone, Serialize, Deserialize)]
pub struct StoredOAuthTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub scope: String,
}

impl std::fmt::Debug for StoredOAuthTokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredOAuthTokens")
            .field("access_token", &"[REDACTED]")
            .field(
                "refresh_token",
                &self.refresh_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("expires_at", &self.expires_at)
            .field("scope", &self.scope)
            .finish()
    }
}

pub struct CredentialStore;

impl CredentialStore {
    fn key_for(account_id: &str) -> String {
        format!("oauth:{account_id}")
    }

    pub fn save_tokens(account_id: &str, tokens: &StoredOAuthTokens) -> AppResult<()> {
        let entry = Entry::new(SERVICE_NAME, &Self::key_for(account_id))
            .map_err(|e| AppError::SecurityViolation(format!("Credential Manager error: {e}")))?;
        let serialized = serde_json::to_string(tokens)
            .map_err(|e| AppError::SecurityViolation(format!("Token serialization failed: {e}")))?;
        entry
            .set_password(&serialized)
            .map_err(|e| AppError::SecurityViolation(format!("Failed to save credentials: {e}")))
    }

    pub fn load_tokens(account_id: &str) -> AppResult<Option<StoredOAuthTokens>> {
        let entry = Entry::new(SERVICE_NAME, &Self::key_for(account_id))
            .map_err(|e| AppError::SecurityViolation(format!("Credential Manager error: {e}")))?;
        match entry.get_password() {
            Ok(raw) => {
                let tokens: StoredOAuthTokens = serde_json::from_str(&raw).map_err(|e| {
                    AppError::SecurityViolation(format!("Corrupted credential record: {e}"))
                })?;
                Ok(Some(tokens))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AppError::SecurityViolation(format!(
                "Failed to load credentials: {e}"
            ))),
        }
    }

    pub fn delete_tokens(account_id: &str) -> AppResult<()> {
        let entry = Entry::new(SERVICE_NAME, &Self::key_for(account_id))
            .map_err(|e| AppError::SecurityViolation(format!("Credential Manager error: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::SecurityViolation(format!(
                "Failed to delete credentials: {e}"
            ))),
        }
    }
}
