use crate::core::errors::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const GMAIL_MODIFY_SCOPE: &str = "https://www.googleapis.com/auth/gmail.modify";
pub const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";

/// Strictly validates a Google OAuth endpoint URL against an exact expected host and path.
/// Rejects HTTP, lookalike hosts, explicit ports, userinfo credentials, queries, fragments, and malformed URLs.
pub fn validate_google_oauth_endpoint(
    raw: &str,
    expected_host: &str,
    expected_path: &str,
    label: &str,
) -> AppResult<String> {
    let trimmed = raw.trim();
    let parsed = url::Url::parse(trimmed).map_err(|_| {
        AppError::InvalidCredentials(format!("Malformed Google OAuth {label} endpoint URL"))
    })?;

    if parsed.scheme() != "https" {
        return Err(AppError::InvalidCredentials(format!(
            "Google OAuth {label} endpoint must use HTTPS"
        )));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::InvalidCredentials(format!(
            "Google OAuth {label} endpoint must not contain userinfo credentials"
        )));
    }
    if parsed.port().is_some() {
        return Err(AppError::InvalidCredentials(format!(
            "Google OAuth {label} endpoint must not specify a custom port"
        )));
    }
    // Reject explicit default port `:443` in authority as well
    if let Some(authority) = trimmed
        .strip_prefix("https://")
        .and_then(|s| s.split('/').next())
    {
        if authority.contains(':') {
            return Err(AppError::InvalidCredentials(format!(
                "Google OAuth {label} endpoint must not specify a port"
            )));
        }
    }
    let host = parsed.host_str().unwrap_or("");
    if !host.eq_ignore_ascii_case(expected_host) {
        return Err(AppError::InvalidCredentials(format!(
            "Untrusted host '{host}' for Google OAuth {label} endpoint; expected '{expected_host}'"
        )));
    }
    if parsed.path() != expected_path {
        return Err(AppError::InvalidCredentials(format!(
            "Invalid path '{}' for Google OAuth {label} endpoint; expected '{expected_path}'",
            parsed.path()
        )));
    }
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(AppError::InvalidCredentials(format!(
            "Google OAuth {label} endpoint must not contain query parameters or fragments"
        )));
    }

    Ok(format!("https://{expected_host}{expected_path}"))
}

#[derive(Clone, Deserialize)]
struct GoogleOAuthFile {
    installed: Option<InstalledClientConfig>,
}

#[derive(Clone, Deserialize)]
struct InstalledClientConfig {
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
    project_id: Option<String>,
    auth_uri: Option<String>,
    token_uri: Option<String>,
    redirect_uris: Option<Vec<String>>,
}

#[derive(Clone)]
pub struct OAuthClientConfig {
    pub client_id: String,
    /// Optional public-client metadata from Google's Desktop JSON. Never serialized, never logged.
    pub(crate) client_secret: Option<String>,
    pub project_id: String,
    pub auth_uri: String,
    pub token_uri: String,
    pub source_path: String,
}

impl std::fmt::Debug for OAuthClientConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OAuthClientConfig")
            .field("client_id", &self.client_id)
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("project_id", &self.project_id)
            .field("auth_uri", &self.auth_uri)
            .field("token_uri", &self.token_uri)
            .field("source_path", &self.source_path)
            .finish()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct OAuthStatusDto {
    pub configured: bool,
    pub project_id: Option<String>,
    pub client_id_preview: Option<String>,
    pub scopes: Vec<String>,
    pub external_testing_notice: String,
    pub config_path_hint: String,
}

#[derive(Debug, Clone)]
pub struct AppConfiguration {
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
    pub attachments_dir: PathBuf,
    pub oauth_client: Option<OAuthClientConfig>,
}

impl AppConfiguration {
    pub fn load() -> AppResult<Self> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("UniversalMail");

        let data_dir = base_dir.join("data");
        let attachments_dir = base_dir.join("attachments");
        std::fs::create_dir_all(&data_dir)?;
        std::fs::create_dir_all(&attachments_dir)?;

        let database_path = data_dir.join("universalmail.db");
        let oauth_client = Self::discover_oauth_config(&base_dir);

        Ok(Self {
            data_dir,
            database_path,
            attachments_dir,
            oauth_client,
        })
    }

    fn discover_oauth_config(app_base_dir: &Path) -> Option<OAuthClientConfig> {
        let candidates = [
            std::env::var("UNIVERSALMAIL_OAUTH_CONFIG")
                .ok()
                .map(PathBuf::from),
            Some(PathBuf::from("credentials/google-oauth.json")),
            Some(PathBuf::from("../credentials/google-oauth.json")),
            Some(app_base_dir.join("config").join("google-oauth.json")),
        ];

        for candidate in candidates.into_iter().flatten() {
            if candidate.exists() {
                if let Ok(cfg) = Self::parse_oauth_file(&candidate) {
                    return Some(cfg);
                }
            }
        }
        None
    }

    pub fn parse_oauth_file(path: &Path) -> AppResult<OAuthClientConfig> {
        let raw = std::fs::read_to_string(path)?;
        let parsed: GoogleOAuthFile = serde_json::from_str(&raw).map_err(|e| {
            AppError::InvalidCredentials(format!("Malformed google-oauth.json: {e}"))
        })?;

        let installed = parsed.installed.ok_or_else(|| {
            AppError::InvalidCredentials(
                "google-oauth.json must contain an 'installed' Desktop OAuth client object".into(),
            )
        })?;

        if installed.client_id.trim().is_empty() {
            return Err(AppError::InvalidCredentials(
                "Desktop OAuth client_id cannot be empty".into(),
            ));
        }

        let auth_uri_raw = installed
            .auth_uri
            .unwrap_or_else(|| GOOGLE_AUTH_ENDPOINT.into());
        let token_uri_raw = installed
            .token_uri
            .unwrap_or_else(|| GOOGLE_TOKEN_ENDPOINT.into());

        let auth_uri = validate_google_oauth_endpoint(
            &auth_uri_raw,
            "accounts.google.com",
            "/o/oauth2/v2/auth",
            "authorization",
        )?;
        let token_uri = validate_google_oauth_endpoint(
            &token_uri_raw,
            "oauth2.googleapis.com",
            "/token",
            "token",
        )?;

        let redirects = installed.redirect_uris.unwrap_or_default();
        let has_loopback = redirects
            .iter()
            .any(|r| r.starts_with("http://localhost") || r.starts_with("http://127.0.0.1"));
        if !has_loopback {
            return Err(AppError::InvalidCredentials(
                "Desktop OAuth client must allow a loopback redirect URI (http://localhost or http://127.0.0.1)"
                    .into(),
            ));
        }

        Ok(OAuthClientConfig {
            client_id: installed.client_id,
            client_secret: installed.client_secret.filter(|s| !s.trim().is_empty()),
            project_id: installed.project_id.unwrap_or_else(|| "unknown".into()),
            auth_uri,
            token_uri,
            source_path: path.display().to_string(),
        })
    }

    pub fn oauth_status(&self) -> OAuthStatusDto {
        match &self.oauth_client {
            Some(cfg) => {
                let preview = if cfg.client_id.len() > 16 {
                    format!(
                        "{}...{}",
                        &cfg.client_id[..10],
                        &cfg.client_id[cfg.client_id.len() - 12..]
                    )
                } else {
                    "configured".to_string()
                };
                OAuthStatusDto {
                    configured: true,
                    project_id: Some(cfg.project_id.clone()),
                    client_id_preview: Some(preview),
                    scopes: vec![GMAIL_MODIFY_SCOPE.to_string()],
                    external_testing_notice: "Google OAuth apps in External Testing mode expire refresh tokens after 7 days. Reconnect accounts smoothly when prompted until Production verification is complete.".into(),
                    config_path_hint: cfg.source_path.clone(),
                }
            }
            None => OAuthStatusDto {
                configured: false,
                project_id: None,
                client_id_preview: None,
                scopes: vec![GMAIL_MODIFY_SCOPE.to_string()],
                external_testing_notice: "Place your Google Desktop OAuth JSON at credentials/google-oauth.json or %LOCALAPPDATA%\\UniversalMail\\config\\google-oauth.json.".into(),
                config_path_hint: "credentials/google-oauth.json".into(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_local_google_oauth_config_without_exposing_credentials() {
        let candidates = [
            PathBuf::from("credentials/google-oauth.json"),
            PathBuf::from("../credentials/google-oauth.json"),
        ];
        if let Some(path) = candidates.into_iter().find(|p| p.exists()) {
            let cfg = AppConfiguration::parse_oauth_file(&path)
                .expect("Local credentials/google-oauth.json must be valid Desktop OAuth config");
            assert!(!cfg.client_id.trim().is_empty());
            assert!(cfg.auth_uri.starts_with("https://"));
            assert!(cfg.token_uri.starts_with("https://"));

            let debug_repr = format!("{cfg:?}");
            if let Some(secret) = &cfg.client_secret {
                assert!(!debug_repr.contains(secret));
                assert!(debug_repr.contains("[REDACTED]"));
            }
        }
    }

    #[test]
    fn rejects_non_desktop_oauth_json() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("web.json");
        std::fs::write(
            &path,
            r#"{"web":{"client_id":"abc","redirect_uris":["https://example.com"]}}"#,
        )
        .unwrap();
        let err = AppConfiguration::parse_oauth_file(&path).unwrap_err();
        assert_eq!(err.code(), "INVALID_CREDENTIALS");
    }

    #[test]
    fn parses_desktop_oauth_json_with_optional_client_secret_redacted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop.json");
        let secret_val = "dummy-test-secret-value";
        std::fs::write(
            &path,
            format!(
                r#"{{"installed":{{"client_id":"dummy-client-id.example.invalid","project_id":"demo","auth_uri":"https://accounts.google.com/o/oauth2/v2/auth","token_uri":"https://oauth2.googleapis.com/token","client_secret":"{secret_val}","redirect_uris":["http://localhost"]}}}}"#
            ),
        )
        .unwrap();

        let cfg = AppConfiguration::parse_oauth_file(&path).unwrap();
        assert_eq!(cfg.client_secret.as_deref(), Some(secret_val));

        let debug_repr = format!("{cfg:?}");
        assert!(!debug_repr.contains(secret_val));
        assert!(debug_repr.contains("[REDACTED]"));
    }

    #[test]
    fn validates_strict_google_oauth_endpoints_and_rejects_substitutions() {
        // 1. Valid Google authorization endpoint
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://accounts.google.com/o/oauth2/v2/auth",
                "accounts.google.com",
                "/o/oauth2/v2/auth",
                "authorization"
            )
            .unwrap(),
            "https://accounts.google.com/o/oauth2/v2/auth"
        );

        // 2. Valid Google token endpoint
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://oauth2.googleapis.com/token",
                "oauth2.googleapis.com",
                "/token",
                "token"
            )
            .unwrap(),
            "https://oauth2.googleapis.com/token"
        );

        // 3. Attacker-controlled HTTPS hostname
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://evil-oauth.example.com/token",
                "oauth2.googleapis.com",
                "/token",
                "token"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 4. Lookalike hostname
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://accounts.google.com.attacker.com/o/oauth2/v2/auth",
                "accounts.google.com",
                "/o/oauth2/v2/auth",
                "authorization"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 5. HTTP endpoint
        assert_eq!(
            validate_google_oauth_endpoint(
                "http://accounts.google.com/o/oauth2/v2/auth",
                "accounts.google.com",
                "/o/oauth2/v2/auth",
                "authorization"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 6. Unexpected port (and explicit :443)
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://oauth2.googleapis.com:8443/token",
                "oauth2.googleapis.com",
                "/token",
                "token"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://oauth2.googleapis.com:443/token",
                "oauth2.googleapis.com",
                "/token",
                "token"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 7. URL containing username/password
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://user:pass@accounts.google.com/o/oauth2/v2/auth",
                "accounts.google.com",
                "/o/oauth2/v2/auth",
                "authorization"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 8. Invalid path
        assert_eq!(
            validate_google_oauth_endpoint(
                "https://accounts.google.com/o/oauth2/auth",
                "accounts.google.com",
                "/o/oauth2/v2/auth",
                "authorization"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );

        // 9. Malformed URL
        assert_eq!(
            validate_google_oauth_endpoint(
                "not a valid url",
                "oauth2.googleapis.com",
                "/token",
                "token"
            )
            .unwrap_err()
            .code(),
            "INVALID_CREDENTIALS"
        );
    }
}
