use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use url::Url;

pub struct PinnedOAuthPolicy {
    pub auth_hosts: &'static [&'static str],
    pub token_hosts: &'static [&'static str],
    pub default_auth_uri: &'static str,
    pub default_token_uri: &'static str,
    pub scope: &'static str,
}

pub fn get_policy(provider: &str) -> Result<PinnedOAuthPolicy, String> {
    match provider {
        "google" => Ok(PinnedOAuthPolicy {
            auth_hosts: &["accounts.google.com"],
            token_hosts: &["oauth2.googleapis.com"],
            default_auth_uri: "https://accounts.google.com/o/oauth2/v2/auth",
            default_token_uri: "https://oauth2.googleapis.com/token",
            scope: "https://mail.google.com/ https://www.googleapis.com/auth/calendar openid email profile",
        }),
        "outlook" => Ok(PinnedOAuthPolicy {
            auth_hosts: &["login.microsoftonline.com"],
            token_hosts: &["login.microsoftonline.com"],
            default_auth_uri: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            default_token_uri: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scope: "openid profile email offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send",
        }),
        "outlook_calendar" => Ok(PinnedOAuthPolicy {
            auth_hosts: &["login.microsoftonline.com"],
            token_hosts: &["login.microsoftonline.com"],
            default_auth_uri: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
            default_token_uri: "https://login.microsoftonline.com/common/oauth2/v2.0/token",
            scope: "openid profile email offline_access https://graph.microsoft.com/Calendars.ReadWrite",
        }),
        _ => Err(format!("Unsupported OAuth2 provider: {provider}")),
    }
}

pub struct ValidatedEndpoints {
    pub auth_uri: String,
    pub token_uri: String,
    pub scope: String,
}

pub fn validate_oauth_endpoints(
    provider: &str,
    auth_uri: Option<&str>,
    token_uri: Option<&str>,
) -> Result<ValidatedEndpoints, String> {
    let policy = get_policy(provider)?;
    let parsed_auth = Url::parse(auth_uri.unwrap_or(policy.default_auth_uri))
        .map_err(|_| "SECURITY_UNPINNED_OAUTH_HOST: Malformed auth URI".to_string())?;
    let parsed_token = Url::parse(token_uri.unwrap_or(policy.default_token_uri))
        .map_err(|_| "SECURITY_UNPINNED_OAUTH_HOST: Malformed token URI".to_string())?;

    if parsed_auth.scheme() != "https" || parsed_token.scheme() != "https" {
        return Err("SECURITY_UNPINNED_OAUTH_HOST: OAuth endpoints must use HTTPS".to_string());
    }
    let auth_host = parsed_auth.host_str().unwrap_or("");
    let token_host = parsed_token.host_str().unwrap_or("");

    if !policy.auth_hosts.contains(&auth_host) || !policy.token_hosts.contains(&token_host) {
        return Err(format!(
            "SECURITY_UNPINNED_OAUTH_HOST: Blocked unpinned OAuth host auth={auth_host}, token={token_host}"
        ));
    }

    Ok(ValidatedEndpoints {
        auth_uri: parsed_auth.to_string(),
        token_uri: parsed_token.to_string(),
        scope: policy.scope.to_string(),
    })
}

fn extract_identity_from_id_token(id_token: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(jwt) = id_token else {
        return (None, None);
    };
    let mut parts = jwt.split('.');
    let _header = parts.next();
    let Some(payload_b64) = parts.next() else {
        return (None, None);
    };
    let Ok(bytes) = URL_SAFE_NO_PAD.decode(payload_b64) else {
        return (None, None);
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return (None, None);
    };
    let email = v
        .get("email")
        .or_else(|| v.get("preferred_username"))
        .or_else(|| v.get("upn"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string());
    let name = v.get("name").and_then(|x| x.as_str()).map(|s| s.to_string());
    (email, name)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthTokenResult {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
    pub token_uri: String,
    pub client_id: String,
    pub client_secret: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_name: Option<String>,
}

pub fn start_loopback_oauth_flow(
    provider: &str,
    client_id: &str,
    client_secret: Option<&str>,
    auth_uri: Option<&str>,
    token_uri: Option<&str>,
) -> Result<OAuthTokenResult, String> {
    let clean_id = client_id.trim();
    if clean_id.is_empty() {
        return Err("OAuth client_id is required".to_string());
    }
    let endpoints = validate_oauth_endpoints(provider, auth_uri, token_uri)?;

    let mut verifier_bytes = [0u8; 64];
    rand::thread_rng().fill_bytes(&mut verifier_bytes);
    let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));

    let mut state_bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut state_bytes);
    let expected_state = URL_SAFE_NO_PAD.encode(state_bytes);

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let mut auth_url = Url::parse(&endpoints.auth_uri).map_err(|e| e.to_string())?;
    {
        let mut qp = auth_url.query_pairs_mut();
        qp.append_pair("client_id", clean_id);
        qp.append_pair("redirect_uri", &redirect_uri);
        qp.append_pair("response_type", "code");
        qp.append_pair("scope", &endpoints.scope);
        qp.append_pair("code_challenge", &challenge);
        qp.append_pair("code_challenge_method", "S256");
        qp.append_pair("state", &expected_state);
        if provider == "google" {
            qp.append_pair("access_type", "offline");
            qp.append_pair("prompt", "consent select_account");
        } else if provider == "outlook" {
            qp.append_pair("prompt", "select_account");
        }
    }

    open::that(auth_url.as_str()).map_err(|e| format!("Could not open browser: {e}"))?;

    let deadline = Instant::now() + Duration::from_secs(180);
    let mut code_opt: Option<String> = None;

    while Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let raw_target = first_line.split_whitespace().nth(1).unwrap_or("/");

                let full_url = Url::parse(&format!("http://127.0.0.1:{port}{raw_target}"))
                    .unwrap_or_else(|_| Url::parse("http://127.0.0.1/").unwrap());

                if full_url.path() != "/callback" {
                    let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nConnection: close\r\n\r\n");
                    continue;
                }

                let mut err_param = None;
                let mut code = None;
                let mut state = None;
                for (k, v) in full_url.query_pairs() {
                    if k == "error" {
                        err_param = Some(v.to_string());
                    } else if k == "code" {
                        code = Some(v.to_string());
                    } else if k == "state" {
                        state = Some(v.to_string());
                    }
                }

                if let Some(ep) = err_param {
                    let html = "<html><body style=\"background:#fff;color:#0a0a0b;font-family:Segoe UI,sans-serif;padding:48px\"><h2>UniversalMail Sign-In Cancelled</h2><p>You can close this tab.</p></body></html>";
                    let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
                    let _ = stream.write_all(resp.as_bytes());
                    return Err(format!("OAuth cancelled: {ep}"));
                }

                let state_ok = state
                    .as_deref()
                    .map(|s| {
                        s.len() == expected_state.len()
                            && bool::from(s.as_bytes().ct_eq(expected_state.as_bytes()))
                    })
                    .unwrap_or(false);

                if !state_ok || code.is_none() {
                    let html = "<html><body style=\"background:#fff;color:#e5484d;font-family:Segoe UI,sans-serif;padding:48px\"><h2>Invalid OAuth State</h2><p>Security check failed. Close this tab and try again.</p></body></html>";
                    let resp = format!("HTTP/1.1 400 Bad Request\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
                    let _ = stream.write_all(resp.as_bytes());
                    return Err("OAuth state verification failed".to_string());
                }

                let html = "<html><body style=\"background:#ffffff;color:#0a0a0b;font-family:Segoe UI,sans-serif;padding:48px;max-width:520px;margin:40px auto;border:1px solid rgba(10,10,12,0.12);border-radius:20px;\"><h2>UniversalMail Connected</h2><p style=\"color:#56565d;\">Authentication complete. You can close this tab and return to UniversalMail.</p></body></html>";
                let resp = format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", html.len(), html);
                let _ = stream.write_all(resp.as_bytes());
                code_opt = code;
                break;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(e.to_string()),
        }
    }

    let code = code_opt.ok_or_else(|| "OAuth sign-in timed out after 180 seconds".to_string())?;

    let mut form: Vec<(&str, String)> = vec![
        ("client_id", clean_id.to_string()),
        ("code", code),
        ("code_verifier", verifier),
        ("grant_type", "authorization_code".to_string()),
        ("redirect_uri", redirect_uri),
    ];
    if let Some(sec) = client_secret {
        if !sec.trim().is_empty() {
            form.push(("client_secret", sec.trim().to_string()));
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let token_res = client
        .post(&endpoints.token_uri)
        .form(&form)
        .send()
        .map_err(|e| e.to_string())?;
    let status = token_res.status();
    let token_json: serde_json::Value = token_res.json().map_err(|e| e.to_string())?;
    if !status.is_success() || token_json.get("access_token").and_then(|v| v.as_str()).is_none() {
        let msg = token_json
            .get("error_description")
            .or_else(|| token_json.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("Token exchange failed");
        return Err(msg.to_string());
    }

    let access_token = token_json["access_token"].as_str().unwrap_or("").to_string();
    let refresh_token = token_json
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let expires_in = token_json
        .get("expires_in")
        .and_then(|v| v.as_i64())
        .unwrap_or(3600);
    let id_token = token_json.get("id_token").and_then(|v| v.as_str());

    let (mut detected_email, mut detected_name) = extract_identity_from_id_token(id_token);
    if detected_email.is_none() && provider == "google" {
        if let Ok(ui_res) = client
            .get("https://openidconnect.googleapis.com/v1/userinfo")
            .bearer_auth(&access_token)
            .send()
        {
            if let Ok(ui_json) = ui_res.json::<serde_json::Value>() {
                detected_email = ui_json
                    .get("email")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                if detected_name.is_none() {
                    detected_name = ui_json
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string());
                }
            }
        }
    }

    let now_ms = chrono::Utc::now().timestamp_millis();
    Ok(OAuthTokenResult {
        access_token,
        refresh_token,
        expires_at: now_ms + expires_in * 1000,
        token_uri: endpoints.token_uri,
        client_id: clean_id.to_string(),
        client_secret: client_secret
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        detected_email,
        detected_name,
    })
}

pub fn refresh_oauth_token(
    provider: &str,
    creds: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let token_uri = creds.get("tokenUri").and_then(|v| v.as_str());
    let endpoints = validate_oauth_endpoints(provider, None, token_uri)?;
    let refresh_token = creds
        .get("refreshToken")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "No refresh token stored; reconnect account".to_string())?;
    let client_id = creds
        .get("clientId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing OAuth clientId".to_string())?;

    let mut form = vec![
        ("client_id", client_id.to_string()),
        ("refresh_token", refresh_token.to_string()),
        ("grant_type", "refresh_token".to_string()),
    ];
    if let Some(sec) = creds.get("clientSecret").and_then(|v| v.as_str()) {
        if !sec.is_empty() {
            form.push(("client_secret", sec.to_string()));
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client
        .post(&endpoints.token_uri)
        .form(&form)
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let json: serde_json::Value = res.json().map_err(|e| e.to_string())?;
    if !status.is_success() || json.get("access_token").and_then(|v| v.as_str()).is_none() {
        let msg = json
            .get("error_description")
            .or_else(|| json.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("OAuth refresh failed");
        return Err(msg.to_string());
    }

    let mut updated = creds.clone();
    updated["accessToken"] = serde_json::Value::String(
        json["access_token"].as_str().unwrap_or("").to_string(),
    );
    if let Some(rt) = json.get("refresh_token").and_then(|v| v.as_str()) {
        updated["refreshToken"] = serde_json::Value::String(rt.to_string());
    }
    let expires_in = json.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    updated["expiresAt"] =
        serde_json::Value::Number((chrono::Utc::now().timestamp_millis() + expires_in * 1000).into());
    Ok(updated)
}

pub fn refresh_outlook_calendar_token(creds: &serde_json::Value) -> Result<serde_json::Value, String> {
    let endpoints = validate_oauth_endpoints("outlook_calendar", None, None)?;
    let refresh_token = creds
        .get("calendarRefreshToken")
        .or_else(|| creds.get("refreshToken"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "CALENDAR_SCOPE_REQUIRED: Click Enable Calendar for Outlook".to_string())?;
    let client_id = creds
        .get("clientId")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Missing OAuth clientId".to_string())?;

    let mut form = vec![
        ("client_id", client_id.to_string()),
        ("refresh_token", refresh_token.to_string()),
        ("grant_type", "refresh_token".to_string()),
        ("scope", endpoints.scope.clone()),
    ];
    if let Some(sec) = creds.get("clientSecret").and_then(|v| v.as_str()) {
        if !sec.is_empty() {
            form.push(("client_secret", sec.to_string()));
        }
    }

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let res = client
        .post(&endpoints.token_uri)
        .form(&form)
        .send()
        .map_err(|e| e.to_string())?;
    let status = res.status();
    let json: serde_json::Value = res.json().map_err(|e| e.to_string())?;
    if !status.is_success() || json.get("access_token").and_then(|v| v.as_str()).is_none() {
        let msg = json
            .get("error_description")
            .or_else(|| json.get("error"))
            .and_then(|v| v.as_str())
            .unwrap_or("CALENDAR_SCOPE_REQUIRED: Outlook calendar consent required");
        return Err(format!("CALENDAR_SCOPE_REQUIRED: {msg}"));
    }

    let mut updated = creds.clone();
    updated["calendarAccessToken"] = serde_json::Value::String(
        json["access_token"].as_str().unwrap_or("").to_string(),
    );
    if let Some(rt) = json.get("refresh_token").and_then(|v| v.as_str()) {
        updated["calendarRefreshToken"] = serde_json::Value::String(rt.to_string());
    }
    let expires_in = json.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    updated["calendarExpiresAt"] =
        serde_json::Value::Number((chrono::Utc::now().timestamp_millis() + expires_in * 1000).into());
    Ok(updated)
}
