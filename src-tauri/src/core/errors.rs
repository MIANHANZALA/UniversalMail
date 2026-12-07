use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Configuration error: {0}")]
    Configuration(String),

    #[error("OAuth configuration missing: {0}")]
    OAuthNotConfigured(String),

    #[error("Google sign-in was cancelled or timed out.")]
    OAuthCancelled,

    #[error("Invalid OAuth credentials: {0}")]
    InvalidCredentials(String),

    #[error("OAuth state validation failed. Please retry sign-in.")]
    InvalidOAuthState,

    #[error("Token exchange failed: {0}")]
    TokenExchangeFailed(String),

    #[error("Authentication expired: {0}")]
    AuthExpired(String),

    #[error("Gmail API permission denied: {0}")]
    ApiPermissionDenied(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Authentication failed: {0}")]
    Authentication(String),

    #[error("Account not found: {0}")]
    AccountNotFound(String),

    #[error("Database error: {0}")]
    Database(String),

    #[error("Security violation: {0}")]
    SecurityViolation(String),

    #[error("Gmail API error ({status}): {message}")]
    GmailApi { status: u16, message: String },

    #[error("Gmail API rate limited: {message}")]
    RateLimited {
        retry_after_secs: Option<u64>,
        message: String,
    },

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Serialize)]
pub struct SerializedError {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Configuration(_) => "CONFIGURATION_ERROR",
            AppError::OAuthNotConfigured(_) => "OAUTH_NOT_CONFIGURED",
            AppError::OAuthCancelled => "OAUTH_CANCELLED",
            AppError::InvalidCredentials(_) => "INVALID_CREDENTIALS",
            AppError::InvalidOAuthState => "INVALID_OAUTH_STATE",
            AppError::TokenExchangeFailed(_) => "TOKEN_EXCHANGE_FAILED",
            AppError::AuthExpired(_) => "AUTH_EXPIRED",
            AppError::ApiPermissionDenied(_) => "API_PERMISSION_DENIED",
            AppError::NetworkError(_) => "NETWORK_ERROR",
            AppError::Authentication(_) => "AUTH_ERROR",
            AppError::AccountNotFound(_) => "ACCOUNT_NOT_FOUND",
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::SecurityViolation(_) => "SECURITY_VIOLATION",
            AppError::GmailApi { .. } => "GMAIL_API_ERROR",
            AppError::RateLimited { .. } => "RATE_LIMITED",
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::Io(_) => "IO_ERROR",
        }
    }
}

impl From<AppError> for SerializedError {
    fn from(err: AppError) -> Self {
        Self {
            code: err.code(),
            message: err.to_string(),
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let payload = SerializedError {
            code: self.code(),
            message: self.to_string(),
        };
        payload.serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
