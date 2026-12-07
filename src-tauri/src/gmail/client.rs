use crate::core::errors::{AppError, AppResult};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::time::Duration;

pub const GMAIL_API_BASE: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

/// Builds a shared `reqwest::Client` with connection pooling, keep-alive, and bounded timeouts.
pub fn build_shared_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(8)
        .tcp_keepalive(Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

#[derive(Clone)]
pub struct GmailClient {
    http: reqwest::Client,
    base_url: String,
}

impl Default for GmailClient {
    fn default() -> Self {
        Self::new()
    }
}

impl GmailClient {
    pub fn new() -> Self {
        Self {
            http: build_shared_http_client(),
            base_url: GMAIL_API_BASE.to_string(),
        }
    }

    pub fn with_client(http: reqwest::Client) -> Self {
        Self {
            http,
            base_url: GMAIL_API_BASE.to_string(),
        }
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<u64> {
        headers
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
    }

    fn map_http_error(status: u16, retry_after_secs: Option<u64>, body: String) -> AppError {
        match status {
            401 => AppError::AuthExpired(
                "Gmail access token expired or revoked. Please reconnect.".into(),
            ),
            403 => AppError::ApiPermissionDenied(format!(
                "Insufficient Gmail API permissions for this operation ({body})"
            )),
            429 => AppError::RateLimited {
                retry_after_secs,
                message: format!("Gmail API rate limit exceeded ({body})"),
            },
            _ => AppError::GmailApi {
                status,
                message: body,
            },
        }
    }

    pub async fn get_json<T: DeserializeOwned>(
        &self,
        access_token: &str,
        path: &str,
    ) -> AppResult<T> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .get(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Network error contacting Gmail API: {e}"))
            })?;

        let status = resp.status().as_u16();
        let retry_after = Self::parse_retry_after(resp.headers());
        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(Self::map_http_error(status, retry_after, body));
        }

        resp.json::<T>().await.map_err(|e| AppError::GmailApi {
            status,
            message: format!("Failed to deserialize Gmail response: {e}"),
        })
    }

    pub async fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        access_token: &str,
        path: &str,
        body: &B,
    ) -> AppResult<T> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(access_token)
            .json(body)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Network error contacting Gmail API: {e}"))
            })?;

        let status = resp.status().as_u16();
        let retry_after = Self::parse_retry_after(resp.headers());
        if !resp.status().is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(Self::map_http_error(status, retry_after, err_body));
        }

        resp.json::<T>().await.map_err(|e| AppError::GmailApi {
            status,
            message: format!("Failed to deserialize Gmail response: {e}"),
        })
    }

    pub async fn post_no_content<B: Serialize>(
        &self,
        access_token: &str,
        path: &str,
        body: &B,
    ) -> AppResult<()> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(access_token)
            .json(body)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Network error contacting Gmail API: {e}"))
            })?;

        let status = resp.status().as_u16();
        let retry_after = Self::parse_retry_after(resp.headers());
        if !resp.status().is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(Self::map_http_error(status, retry_after, err_body));
        }
        Ok(())
    }

    pub async fn put_json<B: Serialize, T: DeserializeOwned>(
        &self,
        access_token: &str,
        path: &str,
        body: &B,
    ) -> AppResult<T> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .put(&url)
            .bearer_auth(access_token)
            .json(body)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Network error contacting Gmail API: {e}"))
            })?;

        let status = resp.status().as_u16();
        let retry_after = Self::parse_retry_after(resp.headers());
        if !resp.status().is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(Self::map_http_error(status, retry_after, err_body));
        }

        resp.json::<T>().await.map_err(|e| AppError::GmailApi {
            status,
            message: format!("Failed to deserialize Gmail response: {e}"),
        })
    }

    pub async fn delete_no_content(&self, access_token: &str, path: &str) -> AppResult<()> {
        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .delete(&url)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| {
                AppError::NetworkError(format!("Network error contacting Gmail API: {e}"))
            })?;

        let status = resp.status().as_u16();
        let retry_after = Self::parse_retry_after(resp.headers());
        if !resp.status().is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(Self::map_http_error(status, retry_after, err_body));
        }
        Ok(())
    }
}
