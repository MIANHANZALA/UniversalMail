use crate::auth::callback_server::LoopbackCallbackServer;
use crate::auth::credential_store::{CredentialStore, StoredOAuthTokens};
use crate::auth::pkce::{generate_oauth_state, verify_oauth_state, PkceChallenge};
use crate::core::configuration::{OAuthClientConfig, GMAIL_MODIFY_SCOPE};
use crate::core::errors::{AppError, AppResult};
use chrono::{Duration, Utc};
use serde::Deserialize;
use url::Url;

#[derive(Debug, Deserialize)]
struct TokenExchangeResponse {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: i64,
    scope: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleOAuthErrorBody {
    error: Option<String>,
    error_description: Option<String>,
}

pub struct GoogleOAuthFlow;

impl GoogleOAuthFlow {
    pub fn build_authorization_url(
        cfg: &OAuthClientConfig,
        redirect_uri: &str,
        pkce: &PkceChallenge,
        state: &str,
    ) -> AppResult<String> {
        let mut url = Url::parse(&cfg.auth_uri)
            .map_err(|e| AppError::InvalidCredentials(format!("Invalid auth_uri: {e}")))?;

        url.query_pairs_mut()
            .append_pair("client_id", &cfg.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", GMAIL_MODIFY_SCOPE)
            .append_pair("code_challenge", &pkce.challenge)
            .append_pair("code_challenge_method", pkce.method)
            .append_pair("state", state)
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent select_account");

        Ok(url.to_string())
    }

    pub async fn exchange_code_for_tokens(
        cfg: &OAuthClientConfig,
        code: &str,
        code_verifier: &str,
        redirect_uri: &str,
    ) -> AppResult<StoredOAuthTokens> {
        let mut form_params: Vec<(&str, &str)> = vec![
            ("client_id", cfg.client_id.as_str()),
            ("code", code),
            ("code_verifier", code_verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri),
        ];
        if let Some(secret) = cfg.client_secret.as_deref() {
            form_params.push(("client_secret", secret));
        }

        let http = reqwest::Client::new();
        let response = http
            .post(&cfg.token_uri)
            .form(&form_params)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Unable to reach Google token endpoint: {e}"))
            })?;

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let err_body = response.json::<GoogleOAuthErrorBody>().await.ok();
            let err_code = err_body
                .as_ref()
                .and_then(|b| b.error.as_deref())
                .unwrap_or("unknown_error");
            let err_desc = err_body
                .as_ref()
                .and_then(|b| b.error_description.as_deref())
                .unwrap_or("Token exchange rejected by Google");

            if err_code == "invalid_client" {
                return Err(AppError::InvalidCredentials(format!(
                    "Google rejected client credentials ({err_desc})"
                )));
            }
            if err_code == "invalid_request" && err_desc.contains("client_secret") {
                return Err(AppError::InvalidCredentials(
                    "Google's token endpoint requires the Desktop OAuth client's `client_secret` in credentials/google-oauth.json alongside PKCE. Re-download the full Desktop OAuth JSON from Google Cloud Console (APIs & Services -> Credentials) and replace credentials/google-oauth.json.".into(),
                ));
            }
            return Err(AppError::TokenExchangeFailed(format!(
                "HTTP {status} ({err_code}): {err_desc}"
            )));
        }

        let payload: TokenExchangeResponse = response.json().await.map_err(|e| {
            AppError::TokenExchangeFailed(format!("Malformed token response from Google: {e}"))
        })?;

        Ok(StoredOAuthTokens {
            access_token: payload.access_token,
            refresh_token: payload.refresh_token,
            expires_at: Utc::now() + Duration::seconds(payload.expires_in),
            scope: payload
                .scope
                .unwrap_or_else(|| GMAIL_MODIFY_SCOPE.to_string()),
        })
    }

    pub async fn authenticate_new_account(
        cfg: &OAuthClientConfig,
        temp_account_id: &str,
        open_browser: impl FnOnce(&str) -> AppResult<()>,
    ) -> AppResult<StoredOAuthTokens> {
        let server = LoopbackCallbackServer::bind().await?;
        let pkce = PkceChallenge::generate();
        let expected_state = generate_oauth_state();

        let auth_url =
            Self::build_authorization_url(cfg, &server.redirect_uri, &pkce, &expected_state)?;
        let redirect_uri = server.redirect_uri.clone();

        open_browser(&auth_url)?;

        let callback = server.wait_for_callback(180).await?;
        if !verify_oauth_state(&expected_state, &callback.state) {
            return Err(AppError::InvalidOAuthState);
        }

        let tokens =
            Self::exchange_code_for_tokens(cfg, &callback.code, &pkce.verifier, &redirect_uri)
                .await?;

        CredentialStore::save_tokens(temp_account_id, &tokens)?;
        Ok(tokens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_capturing_token_server(
        status_line: &'static str,
        body: &'static str,
    ) -> (
        String,
        tokio::sync::oneshot::Receiver<HashMap<String, String>>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let req_body = req.split("\r\n\r\n").nth(1).unwrap_or("");
                let parsed: HashMap<String, String> =
                    url::form_urlencoded::parse(req_body.as_bytes())
                        .into_owned()
                        .collect();
                let _ = tx.send(parsed);

                let resp = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes()).await;
                let _ = stream.shutdown().await;
            }
        });

        (format!("http://127.0.0.1:{}/token", addr.port()), rx)
    }

    #[test]
    fn authorization_url_contains_pkce_state_and_loopback() {
        let cfg = OAuthClientConfig {
            client_id: "12345.apps.googleusercontent.com".into(),
            client_secret: None,
            project_id: "universalmail-test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".into(),
            token_uri: "https://oauth2.googleapis.com/token".into(),
            source_path: "credentials/google-oauth.json".into(),
        };
        let pkce = PkceChallenge::generate();
        let state = generate_oauth_state();
        let url_str = GoogleOAuthFlow::build_authorization_url(
            &cfg,
            "http://127.0.0.1:54321/callback",
            &pkce,
            &state,
        )
        .unwrap();

        let parsed = Url::parse(&url_str).unwrap();
        let params: HashMap<_, _> = parsed.query_pairs().into_owned().collect();

        assert_eq!(
            params.get("response_type").map(String::as_str),
            Some("code")
        );
        assert_eq!(
            params.get("code_challenge_method").map(String::as_str),
            Some("S256")
        );
        assert_eq!(params.get("code_challenge"), Some(&pkce.challenge));
        assert_eq!(params.get("state"), Some(&state));
        assert_eq!(
            params.get("scope").map(String::as_str),
            Some(GMAIL_MODIFY_SCOPE)
        );
        assert_eq!(
            params.get("redirect_uri").map(String::as_str),
            Some("http://127.0.0.1:54321/callback")
        );
    }

    #[tokio::test]
    async fn token_exchange_sends_pkce_params_without_secret_when_absent() {
        let (token_uri, rx) = spawn_capturing_token_server(
            "200 OK",
            r#"{"access_token":"at-1","refresh_token":"rt-1","expires_in":3600}"#,
        )
        .await;

        let cfg = OAuthClientConfig {
            client_id: "test-client.apps.googleusercontent.com".into(),
            client_secret: None,
            project_id: "test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_uri,
            source_path: "credentials/google-oauth.json".into(),
        };

        let tokens = GoogleOAuthFlow::exchange_code_for_tokens(
            &cfg,
            "auth-code-123",
            "pkce-verifier-xyz",
            "http://127.0.0.1:54321/callback",
        )
        .await
        .unwrap();

        assert_eq!(tokens.access_token, "at-1");
        let sent = rx.await.unwrap();
        assert_eq!(
            sent.get("client_id").map(String::as_str),
            Some("test-client.apps.googleusercontent.com")
        );
        assert_eq!(sent.get("code").map(String::as_str), Some("auth-code-123"));
        assert_eq!(
            sent.get("code_verifier").map(String::as_str),
            Some("pkce-verifier-xyz")
        );
        assert_eq!(
            sent.get("grant_type").map(String::as_str),
            Some("authorization_code")
        );
        assert_eq!(
            sent.get("redirect_uri").map(String::as_str),
            Some("http://127.0.0.1:54321/callback")
        );
        assert!(!sent.contains_key("client_secret"));
    }

    #[tokio::test]
    async fn token_exchange_sends_pkce_and_client_secret_when_present() {
        let (token_uri, rx) = spawn_capturing_token_server(
            "200 OK",
            r#"{"access_token":"at-2","refresh_token":"rt-2","expires_in":3600}"#,
        )
        .await;

        let cfg = OAuthClientConfig {
            client_id: "test-client.apps.googleusercontent.com".into(),
            client_secret: Some("local-desktop-secret-value".into()),
            project_id: "test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_uri,
            source_path: "credentials/google-oauth.json".into(),
        };

        let tokens = GoogleOAuthFlow::exchange_code_for_tokens(
            &cfg,
            "auth-code-456",
            "pkce-verifier-abc",
            "http://127.0.0.1:54322/callback",
        )
        .await
        .unwrap();

        assert_eq!(tokens.access_token, "at-2");
        let sent = rx.await.unwrap();
        assert_eq!(
            sent.get("client_secret").map(String::as_str),
            Some("local-desktop-secret-value")
        );
        assert_eq!(
            sent.get("code_verifier").map(String::as_str),
            Some("pkce-verifier-abc")
        );
    }

    #[tokio::test]
    async fn token_exchange_maps_missing_client_secret_to_invalid_credentials() {
        let (token_uri, _rx) = spawn_capturing_token_server(
            "400 Bad Request",
            r#"{"error":"invalid_request","error_description":"client_secret is missing."}"#,
        )
        .await;

        let cfg = OAuthClientConfig {
            client_id: "test-client.apps.googleusercontent.com".into(),
            client_secret: None,
            project_id: "test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token_uri,
            source_path: "credentials/google-oauth.json".into(),
        };

        let err = GoogleOAuthFlow::exchange_code_for_tokens(
            &cfg,
            "auth-code-789",
            "pkce-verifier-def",
            "http://127.0.0.1:54323/callback",
        )
        .await
        .unwrap_err();

        assert_eq!(err.code(), "INVALID_CREDENTIALS");
    }
}
