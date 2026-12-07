use crate::accounts::account_state::{AccountConnectionStatus, AccountSummary};
use crate::core::errors::{AppError, AppResult};
use std::collections::HashMap;
use tokio::sync::RwLock;

/// Manages isolated Gmail account state across 50-100+ concurrent accounts.
pub struct AccountManager {
    accounts: RwLock<HashMap<String, AccountSummary>>,
}

impl AccountManager {
    pub fn new() -> Self {
        Self {
            accounts: RwLock::new(HashMap::new()),
        }
    }

    pub async fn list(&self) -> Vec<AccountSummary> {
        let guard = self.accounts.read().await;
        let mut items: Vec<AccountSummary> = guard.values().cloned().collect();
        items.sort_by_key(|a| a.tab_order);
        items
    }

    pub async fn find_by_email(&self, email: &str) -> Option<AccountSummary> {
        let guard = self.accounts.read().await;
        guard
            .values()
            .find(|a| a.email.eq_ignore_ascii_case(email))
            .cloned()
    }

    pub async fn upsert(&self, account: AccountSummary) {
        let mut guard = self.accounts.write().await;
        guard.insert(account.id.clone(), account);
    }

    pub async fn rename(
        &self,
        account_id: &str,
        custom_label: String,
        color: String,
    ) -> AppResult<AccountSummary> {
        let mut guard = self.accounts.write().await;
        let account = guard
            .get_mut(account_id)
            .ok_or_else(|| AppError::AccountNotFound(account_id.to_string()))?;
        account.custom_label = custom_label;
        account.color = color;
        Ok(account.clone())
    }

    pub async fn set_status(
        &self,
        account_id: &str,
        status: AccountConnectionStatus,
        last_error: Option<String>,
    ) -> AppResult<()> {
        let mut guard = self.accounts.write().await;
        let account = guard
            .get_mut(account_id)
            .ok_or_else(|| AppError::AccountNotFound(account_id.to_string()))?;
        account.status = status;
        account.last_error = last_error;
        Ok(())
    }

    pub async fn remove(&self, account_id: &str) -> AppResult<()> {
        let mut guard = self.accounts.write().await;
        guard
            .remove(account_id)
            .ok_or_else(|| AppError::AccountNotFound(account_id.to_string()))?;
        Ok(())
    }
}
