use crate::auth::credential_store::{CredentialStore, StoredOAuthTokens};
use crate::core::configuration::OAuthClientConfig;
use crate::core::errors::{AppError, AppResult};
use chrono::{Duration, Utc};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct RefreshResponse {
    access_token: String,
    expires_in: i64,
    scope: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RefreshErrorBody {
    error: Option<String>,
    error_description: Option<String>,
}

/// Abstraction for secure token persistence so production uses Windows Credential Manager
/// while unit/integration tests can run deterministically without mutating the OS keyring.
pub trait TokenStore: Send + Sync {
    fn load(&self, account_id: &str) -> AppResult<Option<StoredOAuthTokens>>;
    fn save(&self, account_id: &str, tokens: &StoredOAuthTokens) -> AppResult<()>;
    fn delete(&self, account_id: &str) -> AppResult<()>;
}

pub struct WindowsCredentialStore;

impl TokenStore for WindowsCredentialStore {
    fn load(&self, account_id: &str) -> AppResult<Option<StoredOAuthTokens>> {
        CredentialStore::load_tokens(account_id)
    }

    fn save(&self, account_id: &str, tokens: &StoredOAuthTokens) -> AppResult<()> {
        CredentialStore::save_tokens(account_id, tokens)
    }

    fn delete(&self, account_id: &str) -> AppResult<()> {
        CredentialStore::delete_tokens(account_id)
    }
}

#[derive(Clone)]
pub struct TokenManager {
    http: reqwest::Client,
}

impl Default for TokenManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenManager {
    pub fn new() -> Self {
        Self {
            http: crate::gmail::client::build_shared_http_client(),
        }
    }

    pub fn with_client(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub fn is_expired(tokens: &StoredOAuthTokens) -> bool {
        Utc::now() + Duration::seconds(90) >= tokens.expires_at
    }

    pub async fn get_valid_access_token(
        &self,
        account_id: &str,
        oauth_cfg: &OAuthClientConfig,
    ) -> AppResult<String> {
        self.get_valid_access_token_with_store(account_id, oauth_cfg, &WindowsCredentialStore)
            .await
    }

    pub async fn get_valid_access_token_with_store(
        &self,
        account_id: &str,
        oauth_cfg: &OAuthClientConfig,
        store: &dyn TokenStore,
    ) -> AppResult<String> {
        let tokens = store.load(account_id)?.ok_or_else(|| {
            AppError::AuthExpired("Account credentials not found; reconnect required".into())
        })?;

        if !Self::is_expired(&tokens) {
            return Ok(tokens.access_token);
        }

        self.refresh_access_token_with_store(account_id, oauth_cfg, store)
            .await
    }

    pub async fn force_refresh_with_store(
        &self,
        account_id: &str,
        oauth_cfg: &OAuthClientConfig,
        store: &dyn TokenStore,
    ) -> AppResult<String> {
        self.refresh_access_token_with_store(account_id, oauth_cfg, store)
            .await
    }

    pub async fn refresh_access_token_with_store(
        &self,
        account_id: &str,
        oauth_cfg: &OAuthClientConfig,
        store: &dyn TokenStore,
    ) -> AppResult<String> {
        let mut tokens = store.load(account_id)?.ok_or_else(|| {
            AppError::AuthExpired("Account credentials not found; reconnect required".into())
        })?;

        let refresh_token = tokens.refresh_token.clone().ok_or_else(|| {
            AppError::AuthExpired("No refresh token available; reconnect required".into())
        })?;

        let mut form_params: Vec<(&str, &str)> = vec![
            ("client_id", oauth_cfg.client_id.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ];
        if let Some(secret) = oauth_cfg.client_secret.as_deref() {
            form_params.push(("client_secret", secret));
        }

        let response = self
            .http
            .post(&oauth_cfg.token_uri)
            .form(&form_params)
            .send()
            .await
            .map_err(|e| AppError::NetworkError(format!("Token refresh network error: {e}")))?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let err_body = response.json::<RefreshErrorBody>().await.ok();
            let err_code = err_body
                .as_ref()
                .and_then(|b| b.error.as_deref())
                .unwrap_or("");
            let err_desc = err_body
                .as_ref()
                .and_then(|b| b.error_description.as_deref())
                .unwrap_or("");

            return match err_code {
                "invalid_client" => Err(AppError::InvalidCredentials(
                    "OAuth client credentials rejected during token refresh".into(),
                )),
                "invalid_grant" | "unauthorized_client" => Err(AppError::AuthExpired(format!(
                    "OAuth refresh token expired or revoked ({err_code}{}). Reconnect this account to resume sync.",
                    if err_desc.is_empty() {
                        String::new()
                    } else {
                        format!(": {err_desc}")
                    }
                ))),
                _ if status == 429 || status >= 500 => Err(AppError::GmailApi {
                    status,
                    message: format!("Transient OAuth server error during refresh ({status})"),
                }),
                _ => Err(AppError::AuthExpired(format!(
                    "Google session expired (HTTP {status} {err_code}). Reconnect this account to resume sync."
                ))),
            };
        }

        let refreshed: RefreshResponse = response.json().await.map_err(|e| {
            AppError::TokenExchangeFailed(format!("Invalid token refresh payload: {e}"))
        })?;

        tokens.access_token = refreshed.access_token.clone();
        tokens.expires_at = Utc::now() + Duration::seconds(refreshed.expires_in);
        if let Some(scope) = refreshed.scope {
            tokens.scope = scope;
        }
        // Preserve existing refresh_token if Google omits it on refresh
        if let Some(new_rt) = refreshed.refresh_token {
            if !new_rt.is_empty() {
                tokens.refresh_token = Some(new_rt);
            }
        }
        store.save(account_id, &tokens)?;
        Ok(refreshed.access_token)
    }

    /// Best-effort revocation at Google's endpoint, then unconditionally deletes local
    /// Windows Credential Manager tokens. Returns `Ok(true)` if Google acknowledged revocation.
    pub async fn revoke_account_tokens(&self, account_id: &str) -> AppResult<bool> {
        let mut google_revoked = false;
        if let Some(tokens) = CredentialStore::load_tokens(account_id)? {
            let token_to_revoke = tokens
                .refresh_token
                .as_deref()
                .unwrap_or(&tokens.access_token);
            if let Ok(resp) = self
                .http
                .post("https://oauth2.googleapis.com/revoke")
                .form(&[("token", token_to_revoke)])
                .send()
                .await
            {
                google_revoked = resp.status().is_success();
            }
        }
        CredentialStore::delete_tokens(account_id)?;
        Ok(google_revoked)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Default)]
    pub struct MemoryTokenStore {
        inner: Mutex<HashMap<String, StoredOAuthTokens>>,
    }

    impl TokenStore for MemoryTokenStore {
        fn load(&self, account_id: &str) -> AppResult<Option<StoredOAuthTokens>> {
            Ok(self.inner.lock().unwrap().get(account_id).cloned())
        }

        fn save(&self, account_id: &str, tokens: &StoredOAuthTokens) -> AppResult<()> {
            self.inner
                .lock()
                .unwrap()
                .insert(account_id.to_string(), tokens.clone());
            Ok(())
        }

        fn delete(&self, account_id: &str) -> AppResult<()> {
            self.inner.lock().unwrap().remove(account_id);
            Ok(())
        }
    }

    async fn spawn_mock_token_server(status_line: &str, json_body: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let status_owned = status_line.to_string();
        let body_owned = json_body.to_string();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf).await;
                let resp = format!(
                    "HTTP/1.1 {status_owned}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body_owned}",
                    body_owned.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });

        format!("http://127.0.0.1:{}/token", addr.port())
    }

    fn test_oauth_cfg(token_uri: String) -> OAuthClientConfig {
        OAuthClientConfig {
            client_id: "test-client.apps.googleusercontent.com".into(),
            client_secret: None,
            project_id: "universalmail-test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".into(),
            token_uri,
            source_path: "test".into(),
        }
    }

    #[tokio::test]
    async fn refreshes_expired_access_token_automatically() {
        let token_uri = spawn_mock_token_server(
            "200 OK",
            r#"{"access_token":"new-fresh-access","expires_in":3600,"scope":"https://www.googleapis.com/auth/gmail.modify"}"#,
        )
        .await;

        let store = MemoryTokenStore::default();
        store
            .save(
                "acc-1",
                &StoredOAuthTokens {
                    access_token: "stale-access".into(),
                    refresh_token: Some("valid-refresh-token".into()),
                    expires_at: Utc::now() - Duration::minutes(5),
                    scope: "https://www.googleapis.com/auth/gmail.modify".into(),
                },
            )
            .unwrap();

        let mgr = TokenManager::new();
        let token = mgr
            .get_valid_access_token_with_store("acc-1", &test_oauth_cfg(token_uri), &store)
            .await
            .expect("expired access token should refresh automatically");

        assert_eq!(token, "new-fresh-access");
        let saved = store.load("acc-1").unwrap().unwrap();
        assert_eq!(saved.access_token, "new-fresh-access");
        assert_eq!(saved.refresh_token.as_deref(), Some("valid-refresh-token"));
    }

    #[tokio::test]
    async fn detects_expired_refresh_token_invalid_grant() {
        let token_uri = spawn_mock_token_server(
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"Token has been expired or revoked."}"#,
        )
        .await;

        let store = MemoryTokenStore::default();
        store
            .save(
                "acc-2",
                &StoredOAuthTokens {
                    access_token: "stale-access".into(),
                    refresh_token: Some("expired-7d-refresh".into()),
                    expires_at: Utc::now() - Duration::minutes(5),
                    scope: "https://www.googleapis.com/auth/gmail.modify".into(),
                },
            )
            .unwrap();

        let mgr = TokenManager::new();
        let err = mgr
            .get_valid_access_token_with_store("acc-2", &test_oauth_cfg(token_uri), &store)
            .await
            .unwrap_err();

        assert_eq!(err.code(), "AUTH_EXPIRED");
    }
}
