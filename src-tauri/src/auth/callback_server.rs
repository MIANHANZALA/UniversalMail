use crate::core::errors::{AppError, AppResult};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::{timeout, Duration};
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackResult {
    pub code: String,
    pub state: String,
}

pub struct LoopbackCallbackServer {
    listener: TcpListener,
    pub redirect_uri: String,
}

pub fn parse_callback_request(request_line: &str) -> AppResult<CallbackResult> {
    let path_part = request_line.split_whitespace().nth(1).unwrap_or("/");
    let parsed = Url::parse(&format!("http://127.0.0.1{path_part}"))
        .map_err(|e| AppError::Authentication(format!("Malformed OAuth callback URL: {e}")))?;

    let mut code = None;
    let mut state = None;
    let mut error = None;

    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }

    if let Some(err) = error {
        if err == "access_denied" {
            return Err(AppError::OAuthCancelled);
        }
        return Err(AppError::Authentication(format!(
            "Google OAuth error: {err}"
        )));
    }

    Ok(CallbackResult {
        code: code.ok_or_else(|| AppError::Authentication("Missing authorization code".into()))?,
        state: state.ok_or_else(|| AppError::Authentication("Missing OAuth state".into()))?,
    })
}

impl LoopbackCallbackServer {
    /// Binds to 127.0.0.1 on an OS-assigned ephemeral port for Google Desktop OAuth 2.0 (RFC 8252).
    pub async fn bind() -> AppResult<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");
        Ok(Self {
            listener,
            redirect_uri,
        })
    }

    /// Waits for a single OAuth callback request with a strict timeout and immediately closes.
    pub async fn wait_for_callback(self, timeout_secs: u64) -> AppResult<CallbackResult> {
        let (mut stream, _) = timeout(Duration::from_secs(timeout_secs), self.listener.accept())
            .await
            .map_err(|_| AppError::OAuthCancelled)??;

        let mut buffer = [0u8; 4096];
        let bytes_read = stream.read(&mut buffer).await?;
        let request = String::from_utf8_lossy(&buffer[..bytes_read]);
        let first_line = request.lines().next().unwrap_or("");
        let result = parse_callback_request(first_line);

        let response_body = match &result {
            Ok(_) => "<html><body style='background:#0b0d11;color:#eceef2;font-family:Segoe UI,sans-serif;padding:48px'><h2>UniversalMail Connected</h2><p>Authentication complete. You may close this browser tab and return to UniversalMail.</p></body></html>",
            Err(_) => "<html><body style='background:#0b0d11;color:#eceef2;font-family:Segoe UI,sans-serif;padding:48px'><h2>UniversalMail Authentication Cancelled</h2><p>You may close this tab and return to UniversalMail.</p></body></html>",
        };

        let http_response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            response_body.len(),
            response_body
        );
        let _ = stream.write_all(http_response.as_bytes()).await;
        let _ = stream.shutdown().await;

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_callback() {
        let res =
            parse_callback_request("GET /callback?code=auth_123&state=st_456 HTTP/1.1").unwrap();
        assert_eq!(res.code, "auth_123");
        assert_eq!(res.state, "st_456");
    }

    #[test]
    fn maps_access_denied_to_oauth_cancelled() {
        let err = parse_callback_request("GET /callback?error=access_denied&state=st_456 HTTP/1.1")
            .unwrap_err();
        assert_eq!(err.code(), "OAUTH_CANCELLED");
    }

    #[test]
    fn rejects_missing_state_or_code() {
        assert!(parse_callback_request("GET /callback?code=abc HTTP/1.1").is_err());
        assert!(parse_callback_request("GET /callback?state=xyz HTTP/1.1").is_err());
    }
}
