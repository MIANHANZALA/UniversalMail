use crate::core::errors::AppResult;
use crate::gmail::client::GmailClient;
use crate::security::attachment_validation::sanitize_filename;
use base64::{
    engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine as _,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize)]
pub struct OutgoingAttachmentInput {
    pub filename: String,
    pub mime_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OutgoingEmailRequest {
    pub account_id: String,
    pub from_email: String,
    pub from_name: String,
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub bcc: Vec<String>,
    pub subject: String,
    pub body_text: String,
    #[serde(default)]
    pub body_html: Option<String>,
    #[serde(default)]
    pub in_reply_to: Option<String>,
    #[serde(default)]
    pub thread_id: Option<String>,
    #[serde(default)]
    pub attachments: Vec<OutgoingAttachmentInput>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SendMessagePayload {
    raw: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentMessageResponse {
    pub id: String,
    pub thread_id: String,
    #[serde(default)]
    pub label_ids: Vec<String>,
}

fn sanitize_header_value(raw: &str) -> String {
    raw.replace(['\r', '\n'], " ").trim().to_string()
}

/// Builds a standards-compliant RFC 2822 / MIME message and base64url-encodes it for Gmail `messages.send`.
pub fn build_raw_mime_message(req: &OutgoingEmailRequest) -> String {
    let from_hdr = if req.from_name.trim().is_empty() {
        sanitize_header_value(&req.from_email)
    } else {
        format!(
            "\"{}\" <{}>",
            sanitize_header_value(&req.from_name).replace('"', "'"),
            sanitize_header_value(&req.from_email)
        )
    };

    let mut headers = Vec::new();
    headers.push(format!("From: {from_hdr}"));
    headers.push(format!("To: {}", sanitize_header_value(&req.to.join(", "))));
    if !req.cc.is_empty() {
        headers.push(format!("Cc: {}", sanitize_header_value(&req.cc.join(", "))));
    }
    if !req.bcc.is_empty() {
        headers.push(format!(
            "Bcc: {}",
            sanitize_header_value(&req.bcc.join(", "))
        ));
    }
    headers.push(format!("Subject: {}", sanitize_header_value(&req.subject)));
    headers.push("MIME-Version: 1.0".to_string());
    if let Some(reply_id) = &req.in_reply_to {
        let clean = sanitize_header_value(reply_id);
        if !clean.is_empty() {
            headers.push(format!("In-Reply-To: {clean}"));
            headers.push(format!("References: {clean}"));
        }
    }

    let alt_boundary = format!("um_alt_{}", Uuid::new_v4().simple());
    let html_part = req.body_html.clone().unwrap_or_else(|| {
        let escaped = req
            .body_text
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('\n', "<br/>");
        format!("<div>{escaped}</div>")
    });

    let alt_body = format!(
        "--{alt_boundary}\r\nContent-Type: text/plain; charset=\"UTF-8\"\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{}\r\n--{alt_boundary}\r\nContent-Type: text/html; charset=\"UTF-8\"\r\nContent-Transfer-Encoding: 8bit\r\n\r\n{html_part}\r\n--{alt_boundary}--\r\n",
        req.body_text
    );

    let full_mime = if req.attachments.is_empty() {
        headers.push(format!(
            "Content-Type: multipart/alternative; boundary=\"{alt_boundary}\""
        ));
        format!("{}\r\n\r\n{alt_body}", headers.join("\r\n"))
    } else {
        let mixed_boundary = format!("um_mix_{}", Uuid::new_v4().simple());
        headers.push(format!(
            "Content-Type: multipart/mixed; boundary=\"{mixed_boundary}\""
        ));
        let mut body = format!(
            "{}\r\n\r\n--{mixed_boundary}\r\nContent-Type: multipart/alternative; boundary=\"{alt_boundary}\"\r\n\r\n{alt_body}",
            headers.join("\r\n")
        );

        for att in &req.attachments {
            let safe_name = sanitize_filename(&att.filename);
            let mime = sanitize_header_value(&att.mime_type);
            let wrapped_b64 = att.data_base64.trim();
            body.push_str(&format!(
                "--{mixed_boundary}\r\nContent-Type: {mime}; name=\"{safe_name}\"\r\nContent-Disposition: attachment; filename=\"{safe_name}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{wrapped_b64}\r\n"
            ));
        }
        body.push_str(&format!("--{mixed_boundary}--\r\n"));
        body
    };

    let _ = STANDARD;
    URL_SAFE_NO_PAD.encode(full_mime.as_bytes())
}

pub async fn send_message(
    client: &GmailClient,
    access_token: &str,
    req: &OutgoingEmailRequest,
) -> AppResult<SentMessageResponse> {
    let raw = build_raw_mime_message(req);
    let payload = SendMessagePayload {
        raw,
        thread_id: req.thread_id.clone(),
    };
    client
        .post_json(access_token, "/messages/send", &payload)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_base64url_mime_with_attachments() {
        let req = OutgoingEmailRequest {
            account_id: "acc-1".into(),
            from_email: "sender@gmail.com".into(),
            from_name: "Sender".into(),
            to: vec!["recipient@example.com".into()],
            cc: vec!["cc@example.com".into()],
            bcc: vec![],
            subject: "Quarterly Report\r\nInjected: bad".into(),
            body_text: "Hello world".into(),
            body_html: Some("<p>Hello world</p>".into()),
            in_reply_to: Some("<msg-0@mail.gmail.com>".into()),
            thread_id: Some("thr-1".into()),
            attachments: vec![OutgoingAttachmentInput {
                filename: "../../report.pdf".into(),
                mime_type: "application/pdf".into(),
                data_base64: STANDARD.encode(b"%PDF-1.4"),
            }],
        };

        let raw_b64 = build_raw_mime_message(&req);
        let decoded = String::from_utf8(URL_SAFE_NO_PAD.decode(raw_b64).unwrap()).unwrap();
        assert!(decoded.contains("From: \"Sender\" <sender@gmail.com>"));
        assert!(decoded.contains("To: recipient@example.com"));
        assert!(decoded.contains("Subject: Quarterly Report  Injected: bad"));
        assert!(!decoded.contains("\r\nInjected:"));
        assert!(decoded.contains("In-Reply-To: <msg-0@mail.gmail.com>"));
        assert!(decoded.contains("filename=\"report.pdf\""));
        assert!(!decoded.contains("../../report.pdf"));
    }
}
