use crate::db::{AccountFull, AttachmentInput, MessageInput, VaultDb};
use crate::oauth::refresh_oauth_token;
use crate::sanitizer::sanitize_email_html;
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use imap::Authenticator;
use lettre::message::{header::ContentType, Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::{Credentials as SmtpCredentials, Mechanism};
use lettre::{Message as SmtpMessage, SmtpTransport, Transport};
use mail_parser::{MessageParser, MimeHeaders};
use native_tls::TlsConnector;
use serde::{Deserialize, Serialize};
use std::net::TcpStream;
use std::time::{Duration, Instant};

struct XOAuth2Auth {
    user: String,
    access_token: String,
}

impl Authenticator for XOAuth2Auth {
    type Response = String;
    fn process(&self, _data: &[u8]) -> Self::Response {
        format!("user={}\x01auth=Bearer {}\x01\x01", self.user, self.access_token)
    }
}

pub struct AuthMaterial {
    pub username: String,
    pub password: Option<String>,
    pub access_token: Option<String>,
}

pub fn resolve_auth_material(
    vault: Option<&VaultDb>,
    account_id: Option<&str>,
    provider: &str,
    email: &str,
    auth_mode: &str,
    creds: &serde_json::Value,
) -> Result<AuthMaterial, String> {
    let username = creds
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or(email)
        .to_string();

    if auth_mode == "oauth2" {
        let expires_at = creds.get("expiresAt").and_then(|v| v.as_i64()).unwrap_or(0);
        let now_ms = chrono::Utc::now().timestamp_millis();
        let mut active_creds = creds.clone();
        if (active_creds.get("accessToken").and_then(|v| v.as_str()).is_none()
            || now_ms > expires_at - 60_000)
            && active_creds.get("refreshToken").and_then(|v| v.as_str()).is_some()
        {
            active_creds = refresh_oauth_token(provider, &active_creds)?;
            if let (Some(v), Some(id)) = (vault, account_id) {
                let _ = v.update_account_credentials(id, &active_creds);
            }
        }
        let access_token = active_creds
            .get("accessToken")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "Missing OAuth access token".to_string())?
            .to_string();
        return Ok(AuthMaterial {
            username,
            password: None,
            access_token: Some(access_token),
        });
    }

    let password = creds
        .get("password")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok(AuthMaterial {
        username,
        password: Some(password),
        access_token: None,
    })
}

fn open_imap_session(
    host: &str,
    port: u16,
    auth: &AuthMaterial,
) -> Result<imap::Session<native_tls::TlsStream<TcpStream>>, String> {
    let tls = TlsConnector::builder()
        .build()
        .map_err(|e| format!("TLS init error: {e}"))?;
    let stream = TcpStream::connect((host, port))
        .map_err(|e| format!("IMAP connect failed ({host}:{port}): {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let tls_stream = tls
        .connect(host, stream)
        .map_err(|e| format!("IMAP TLS handshake failed: {e}"))?;

    let client = imap::Client::new(tls_stream);
    if let Some(token) = &auth.access_token {
        let authenticator = XOAuth2Auth {
            user: auth.username.clone(),
            access_token: token.clone(),
        };
        client
            .authenticate("XOAUTH2", &authenticator)
            .map_err(|(e, _)| format!("IMAP XOAUTH2 failed: {e}"))
    } else {
        client
            .login(&auth.username, auth.password.as_deref().unwrap_or(""))
            .map_err(|(e, _)| format!("IMAP login failed: {e}"))
    }
}

fn build_smtp_transport(
    host: &str,
    port: u16,
    secure: bool,
    auth: &AuthMaterial,
) -> Result<SmtpTransport, String> {
    let builder = if secure || port == 465 {
        SmtpTransport::relay(host).map_err(|e| format!("SMTP relay error: {e}"))?
    } else {
        SmtpTransport::starttls_relay(host).map_err(|e| format!("SMTP STARTTLS error: {e}"))?
    };

    let transport = if let Some(token) = &auth.access_token {
        builder
            .port(port)
            .timeout(Some(Duration::from_secs(20)))
            .credentials(SmtpCredentials::new(auth.username.clone(), token.clone()))
            .authentication(vec![Mechanism::Xoauth2])
            .build()
    } else {
        builder
            .port(port)
            .timeout(Some(Duration::from_secs(20)))
            .credentials(SmtpCredentials::new(
                auth.username.clone(),
                auth.password.as_deref().unwrap_or("").to_string(),
            ))
            .build()
    };
    Ok(transport)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionPayload {
    pub email: String,
    pub provider: Option<String>,
    pub auth_mode: Option<String>,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_secure: Option<bool>,
    pub credentials: serde_json::Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionResult {
    pub ok: bool,
    pub imap_ms: u128,
    pub smtp_ms: u128,
    pub mailbox_count: usize,
}

pub fn test_connection(payload: &TestConnectionPayload) -> Result<TestConnectionResult, String> {
    let auth_mode = payload.auth_mode.as_deref().unwrap_or("password");
    let provider = payload.provider.as_deref().unwrap_or("custom");
    let auth = resolve_auth_material(None, None, provider, &payload.email, auth_mode, &payload.credentials)?;

    let t0 = Instant::now();
    let mut session = open_imap_session(&payload.imap_host, payload.imap_port, &auth)?;
    let boxes = session
        .list(Some(""), Some("*"))
        .map_err(|e| format!("IMAP list failed: {e}"))?;
    let mailbox_count = boxes.len();
    let _ = session.logout();
    let imap_ms = t0.elapsed().as_millis();

    let t1 = Instant::now();
    let smtp_secure = payload.smtp_secure.unwrap_or(payload.smtp_port == 465);
    let transport = build_smtp_transport(&payload.smtp_host, payload.smtp_port, smtp_secure, &auth)?;
    let ok = transport
        .test_connection()
        .map_err(|e| format!("SMTP verification failed: {e}"))?;
    if !ok {
        return Err("SMTP server did not respond to NOOP".to_string());
    }
    let smtp_ms = t1.elapsed().as_millis();

    Ok(TestConnectionResult {
        ok: true,
        imap_ms,
        smtp_ms,
        mailbox_count,
    })
}

fn map_remote_folder(remote_path: &str) -> &'static str {
    let lower = remote_path.to_lowercase();
    if lower.contains("trash") || lower.contains("deleted") || lower.contains("bin") {
        "trash"
    } else if lower.contains("junk") || lower.contains("spam") {
        "spam"
    } else if lower.contains("sent") {
        "sent"
    } else if lower.contains("draft") {
        "drafts"
    } else if lower.contains("archive") || lower.contains("all mail") {
        "archive"
    } else {
        "inbox"
    }
}

pub fn sync_account_imap(vault: &VaultDb, acc: &AccountFull, batch_limit: usize) -> Result<usize, String> {
    let auth = resolve_auth_material(
        Some(vault),
        Some(&acc.summary.id),
        &acc.summary.provider,
        &acc.summary.email,
        &acc.summary.auth_mode,
        &acc.credentials,
    )?;

    let mut session = open_imap_session(&acc.summary.imap_host, acc.summary.imap_port, &auth)?;
    let box_names: Vec<String> = session
        .list(Some(""), Some("*"))
        .map(|boxes| boxes.iter().map(|b| b.name().to_string()).collect())
        .unwrap_or_default();

    let label_palette = ["#CFA867", "#3b82f6", "#10b981", "#8b5cf6", "#f59e0b", "#ec4899", "#06b6d4"];
    let mut targets: Vec<(String, String)> = vec![("INBOX".to_string(), "inbox".to_string())];
    for (idx, name) in box_names.into_iter().enumerate() {
        let low = name.to_lowercase();
        let mapped = map_remote_folder(&name);
        if matches!(mapped, "sent" | "drafts" | "archive" | "spam" | "trash") {
            if !targets.iter().any(|(_, m)| m == mapped) {
                targets.push((name, mapped.to_string()));
            }
        } else if low != "inbox"
            && !low.starts_with("[gmail]")
            && !low.starts_with("[google mail]")
            && !matches!(
                low.as_str(),
                "notes" | "outbox" | "starred" | "important" | "all mail" | "chats" | "scheduled" | "snoozed"
            )
        {
            // Auto-import custom Gmail/IMAP labels into UniversalMail Labels
            let clean = name.trim_matches('"').trim();
            if !clean.is_empty() && clean.len() <= 48 {
                let col = label_palette[idx % label_palette.len()];
                let _ = vault.create_label(clean, col);
            }
        }
    }

    let parser = MessageParser::default();
    let mut total_synced = 0usize;

    for (remote_path, local_folder) in targets {
        let Ok(mailbox) = session.select(&remote_path) else {
            continue;
        };
        let uid_validity = mailbox.uid_validity.unwrap_or(0) as i64;
        let cursor = vault.get_folder_cursor(&acc.summary.id, &local_folder);
        let last_uid = cursor
            .as_ref()
            .filter(|(_, uv, _)| *uv == uid_validity)
            .map(|(_, _, u)| *u)
            .unwrap_or(0);

        let search_criteria = if last_uid > 0 {
            format!("UID {}:*", last_uid + 1)
        } else {
            "ALL".to_string()
        };

        let Ok(uid_set) = session.uid_search(&search_criteria) else {
            continue;
        };
        let mut uids: Vec<u32> = uid_set.into_iter().filter(|u| (*u as i64) > last_uid).collect();
        uids.sort_unstable();
        if uids.len() > batch_limit {
            uids = uids[uids.len() - batch_limit..].to_vec();
        }

        if acc.summary.provider == "google" && local_folder == "inbox" {
            if let Ok(primary_set) = session.uid_search("X-GM-RAW \"category:primary\"") {
                let mut p_uids: Vec<u32> = primary_set.into_iter().collect();
                p_uids.sort_unstable();
                let tail_start = p_uids.len().saturating_sub(35);
                let existing = vault.existing_remote_uids(&acc.summary.id, &remote_path);
                for pu in &p_uids[tail_start..] {
                    if !existing.contains(pu) && !uids.contains(pu) {
                        uids.push(*pu);
                    }
                }
                uids.sort_unstable();
            }
        }

        if uids.is_empty() {
            if acc.summary.provider == "google" && local_folder == "inbox" {
                for (gm_query, cat_name) in [
                    ("X-GM-RAW \"category:primary\"", "primary"),
                    ("X-GM-RAW \"category:updates\"", "updates"),
                    ("X-GM-RAW \"category:social\"", "social"),
                    ("X-GM-RAW \"category:promotions\"", "promotions"),
                ] {
                    if let Ok(set) = session.uid_search(gm_query) {
                        let c_uids: Vec<u32> = set.into_iter().collect();
                        vault.sync_gmail_categories_by_uids(&acc.summary.id, &remote_path, &c_uids, cat_name);
                    }
                }
            }
            continue;
        }

        let seq_list = uids
            .iter()
            .map(|u| u.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let Ok(fetches) = session.uid_fetch(&seq_list, "(UID FLAGS INTERNALDATE RFC822)") else {
            continue;
        };

        let mut parsed_batch = Vec::new();
        let mut unsub_meta: Vec<(String, String, String, String, String)> = Vec::new();
        let mut max_uid = last_uid;

        for f in fetches.iter() {
            let uid = f.uid.unwrap_or(0) as i64;
            if uid > max_uid {
                max_uid = uid;
            }
            let Some(raw) = f.body() else {
                continue;
            };
            let is_unread = !f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Seen));
            let is_starred = f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Flagged));
            let internal_date = f
                .internal_date()
                .map(|dt| dt.timestamp_millis())
                .unwrap_or_else(|| chrono::Utc::now().timestamp_millis());

            if let Some(parsed) = parser.parse(raw) {
                let from_addr = parsed.from().and_then(|a| a.first());
                let from_email = from_addr
                    .and_then(|a| a.address())
                    .unwrap_or("")
                    .to_string();
                let from_name = from_addr
                    .and_then(|a| a.name())
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if from_email.is_empty() {
                            "Unknown".to_string()
                        } else {
                            from_email.clone()
                        }
                    });

                let to: Vec<String> = parsed
                    .to()
                    .map(|l| l.iter().filter_map(|a| a.address().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                let cc: Vec<String> = parsed
                    .cc()
                    .map(|l| l.iter().filter_map(|a| a.address().map(|s| s.to_string())).collect())
                    .unwrap_or_default();

                let subject = parsed.subject().unwrap_or("(no subject)").to_string();
                let body_text = parsed.body_text(0).map(|s| s.to_string()).unwrap_or_default();
                let raw_html = parsed
                    .body_html(0)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        let esc = body_text
                            .replace('&', "&amp;")
                            .replace('<', "&lt;")
                            .replace('>', "&gt;")
                            .replace('\n', "<br/>");
                        format!("<p>{esc}</p>")
                    });
                let san = sanitize_email_html(&raw_html);

                let snippet_src = if !body_text.trim().is_empty() {
                    body_text.trim().to_string()
                } else {
                    subject.clone()
                };
                let snippet: String = snippet_src.split_whitespace().collect::<Vec<_>>().join(" ");

                let mut attachments = Vec::new();
                for att in parsed.attachments() {
                    attachments.push(AttachmentInput {
                        id: None,
                        filename: att.attachment_name().unwrap_or("attachment.bin").to_string(),
                        mime_type: att
                            .content_type()
                            .map(|ct| format!("{}/{}", ct.ctype(), ct.subtype().unwrap_or("octet-stream")))
                            .unwrap_or_else(|| "application/octet-stream".to_string()),
                        content_id: att.content_id().map(|s| s.to_string()),
                        is_inline: false,
                        data: att.contents().to_vec(),
                    });
                }

                let mut unsub_url = String::new();
                let mut unsub_mailto = String::new();
                for hdr in parsed.headers() {
                    if hdr.name.as_str().eq_ignore_ascii_case("list-unsubscribe") {
                        let raw_val = match &hdr.value {
                            mail_parser::HeaderValue::Text(s) => s.to_string(),
                            mail_parser::HeaderValue::TextList(list) => list.join(","),
                            _ => String::new(),
                        };
                        for seg in raw_val.split(',') {
                            let clean = seg.trim().trim_start_matches('<').trim_end_matches('>').trim();
                            if (clean.starts_with("https://") || clean.starts_with("http://")) && unsub_url.is_empty() {
                                unsub_url = clean.to_string();
                            } else if clean.to_lowercase().starts_with("mailto:") && unsub_mailto.is_empty() {
                                unsub_mailto = clean[7..].to_string();
                            }
                        }
                    }
                }
                if !unsub_url.is_empty() || !unsub_mailto.is_empty() {
                    let computed_id = format!("{}:{}:{}", acc.summary.id, remote_path, uid);
                    unsub_meta.push((computed_id, from_email.clone(), subject.clone(), unsub_url, unsub_mailto));
                }

                parsed_batch.push(MessageInput {
                    id: None,
                    remote_uid: uid,
                    remote_path: remote_path.clone(),
                    folder: local_folder.clone(),
                    thread_key: None,
                    rfc_message_id: parsed.message_id().map(|s| s.to_string()),
                    in_reply_to: parsed.in_reply_to().as_text().map(|s| s.to_string()),
                    references_list: parsed
                        .references()
                        .as_text_list()
                        .map(|v| v.iter().map(|s| s.to_string()).collect())
                        .unwrap_or_default(),
                    from_name,
                    from_email,
                    to,
                    cc,
                    subject,
                    snippet,
                    body_text,
                    body_html_sanitized: san.html,
                    has_remote_images: san.has_remote_images,
                    is_unread,
                    is_starred,
                    snoozed_until: None,
                    internal_date,
                    size_bytes: raw.len() as i64,
                    is_demo: false,
                    attachments,
                });
            }
        }

        if !parsed_batch.is_empty() {
            total_synced += vault.upsert_messages_batch(&acc.summary.id, parsed_batch)?;
            for (mid, fem, sub, u_url, u_mailto) in unsub_meta {
                vault.set_message_unsubscribe_meta(&mid, &fem, &sub, &u_url, &u_mailto);
            }
            vault.save_folder_cursor(&acc.summary.id, &local_folder, &remote_path, uid_validity, max_uid);
        }

        // Exact Gmail category parity via native IMAP X-GM-RAW (Promotions, Social, Updates, Primary)
        if acc.summary.provider == "google" && local_folder == "inbox" {
            for (gm_query, cat_name) in [
                ("X-GM-RAW \"category:primary\"", "primary"),
                ("X-GM-RAW \"category:updates\"", "updates"),
                ("X-GM-RAW \"category:social\"", "social"),
                ("X-GM-RAW \"category:promotions\"", "promotions"),
            ] {
                if let Ok(set) = session.uid_search(gm_query) {
                    let uids: Vec<u32> = set.into_iter().collect();
                    vault.sync_gmail_categories_by_uids(&acc.summary.id, &remote_path, &uids, cat_name);
                }
            }
        }
    }

    let _ = session.logout();
    Ok(total_synced)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingAttachment {
    pub filename: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendEmailPayload {
    pub account_id: String,
    pub to: Vec<String>,
    pub cc: Option<Vec<String>>,
    pub bcc: Option<Vec<String>>,
    pub subject: String,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub in_reply_to: Option<String>,
    pub attachments: Option<Vec<OutgoingAttachment>>,
}

pub fn send_email_smtp(vault: &VaultDb, acc: &AccountFull, payload: &SendEmailPayload) -> Result<(), String> {
    let auth = resolve_auth_material(
        Some(vault),
        Some(&acc.summary.id),
        &acc.summary.provider,
        &acc.summary.email,
        &acc.summary.auth_mode,
        &acc.credentials,
    )?;

    let from_mb: Mailbox = format!("{} <{}>", acc.summary.display_name, acc.summary.email)
        .parse()
        .map_err(|e| format!("Invalid sender address: {e}"))?;

    let mut builder = SmtpMessage::builder()
        .from(from_mb)
        .subject(&payload.subject);

    for addr in &payload.to {
        let mb: Mailbox = addr.trim().parse().map_err(|e| format!("Invalid recipient {addr}: {e}"))?;
        builder = builder.to(mb);
    }
    if let Some(ccs) = &payload.cc {
        for addr in ccs {
            if addr.trim().is_empty() {
                continue;
            }
            let mb: Mailbox = addr.trim().parse().map_err(|e| format!("Invalid CC {addr}: {e}"))?;
            builder = builder.cc(mb);
        }
    }
    if let Some(bccs) = &payload.bcc {
        for addr in bccs {
            if addr.trim().is_empty() {
                continue;
            }
            let mb: Mailbox = addr.trim().parse().map_err(|e| format!("Invalid BCC {addr}: {e}"))?;
            builder = builder.bcc(mb);
        }
    }
    if let Some(reply_to) = &payload.in_reply_to {
        if !reply_to.is_empty() {
            builder = builder.in_reply_to(reply_to.clone());
        }
    }

    let text_part = payload.body_text.clone().unwrap_or_default();
    let html_part = payload.body_html.clone().unwrap_or_else(|| text_part.clone());
    let alt = MultiPart::alternative()
        .singlepart(SinglePart::plain(text_part.clone()))
        .singlepart(SinglePart::html(html_part.clone()));

    let email_msg = if let Some(atts) = &payload.attachments {
        if atts.is_empty() {
            builder.multipart(alt).map_err(|e| e.to_string())?
        } else {
            let mut mixed = MultiPart::mixed().multipart(alt);
            for a in atts {
                let bytes = B64.decode(&a.data_base64).map_err(|e| e.to_string())?;
                let ct = ContentType::parse(&a.mime_type)
                    .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
                mixed = mixed.singlepart(Attachment::new(a.filename.clone()).body(bytes, ct));
            }
            builder.multipart(mixed).map_err(|e| e.to_string())?
        }
    } else {
        builder.multipart(alt).map_err(|e| e.to_string())?
    };

    let transport = build_smtp_transport(
        &acc.summary.smtp_host,
        acc.summary.smtp_port,
        acc.summary.smtp_secure,
        &auth,
    )?;
    transport
        .send(&email_msg)
        .map_err(|e| format!("SMTP send failed: {e}"))?;

    let san = sanitize_email_html(&html_part);
    vault.upsert_messages_batch(
        &acc.summary.id,
        vec![MessageInput {
            id: None,
            remote_uid: 0,
            remote_path: "Sent".to_string(),
            folder: "sent".to_string(),
            thread_key: None,
            rfc_message_id: None,
            in_reply_to: payload.in_reply_to.clone(),
            references_list: Vec::new(),
            from_name: acc.summary.display_name.clone(),
            from_email: acc.summary.email.clone(),
            to: payload.to.clone(),
            cc: payload.cc.clone().unwrap_or_default(),
            subject: payload.subject.clone(),
            snippet: text_part.chars().take(180).collect(),
            body_text: text_part,
            body_html_sanitized: san.html,
            has_remote_images: san.has_remote_images,
            is_unread: false,
            is_starred: false,
            snoozed_until: None,
            internal_date: chrono::Utc::now().timestamp_millis(),
            size_bytes: 0,
            is_demo: false,
            attachments: Vec::new(),
        }],
    )?;

    Ok(())
}
