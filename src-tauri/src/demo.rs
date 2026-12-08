use crate::db::{AttachmentInput, MessageInput, UpsertAccountInput, VaultDb};
use crate::sanitizer::sanitize_email_html;

pub fn load_demo_workspace(vault: &VaultDb) -> Result<(), String> {
    vault.clear_demo_data();

    let now = chrono::Utc::now().timestamp_millis();
    let min: i64 = 60_000;
    let hr: i64 = 60 * min;
    let day: i64 = 24 * hr;

    let accounts = vec![
        UpsertAccountInput {
            id: Some("demo-google".to_string()),
            provider: "google".to_string(),
            email: "alex@example.com".to_string(),
            display_name: "UniversalMail Contributors".to_string(),
            custom_label: "Google Workspace".to_string(),
            color: "#ea4335".to_string(),
            auth_mode: "app_password".to_string(),
            imap_host: "imap.gmail.com".to_string(),
            imap_port: 993,
            imap_secure: true,
            smtp_host: "smtp.gmail.com".to_string(),
            smtp_port: 465,
            smtp_secure: true,
            credentials: serde_json::json!({"demo": true}),
            signature: String::new(),
            status: "connected".to_string(),
            last_error: None,
            last_synced_at: Some(now - 2 * min),
            is_demo: true,
        },
        UpsertAccountInput {
            id: Some("demo-apple".to_string()),
            provider: "apple".to_string(),
            email: "Morgan@icloud.com".to_string(),
            display_name: "UniversalMail Contributors".to_string(),
            custom_label: "Apple iCloud".to_string(),
            color: "#60a5fa".to_string(),
            auth_mode: "app_password".to_string(),
            imap_host: "imap.mail.me.com".to_string(),
            imap_port: 993,
            imap_secure: true,
            smtp_host: "smtp.mail.me.com".to_string(),
            smtp_port: 587,
            smtp_secure: false,
            credentials: serde_json::json!({"demo": true}),
            signature: String::new(),
            status: "connected".to_string(),
            last_error: None,
            last_synced_at: Some(now - 4 * min),
            is_demo: true,
        },
        UpsertAccountInput {
            id: Some("demo-outlook".to_string()),
            provider: "outlook".to_string(),
            email: "ops@propfirmstudios.com".to_string(),
            display_name: "Prop Firm Studios".to_string(),
            custom_label: "Outlook M365".to_string(),
            color: "#0ea5e9".to_string(),
            auth_mode: "oauth2".to_string(),
            imap_host: "outlook.office365.com".to_string(),
            imap_port: 993,
            imap_secure: true,
            smtp_host: "smtp.office365.com".to_string(),
            smtp_port: 587,
            smtp_secure: false,
            credentials: serde_json::json!({"demo": true}),
            signature: String::new(),
            status: "connected".to_string(),
            last_error: None,
            last_synced_at: Some(now - 6 * min),
            is_demo: true,
        },
        UpsertAccountInput {
            id: Some("demo-hostinger".to_string()),
            provider: "hostinger".to_string(),
            email: "billing@example.com".to_string(),
            display_name: "umail Billing".to_string(),
            custom_label: "Hostinger Mail".to_string(),
            color: "#a855f7".to_string(),
            auth_mode: "password".to_string(),
            imap_host: "imap.hostinger.com".to_string(),
            imap_port: 993,
            imap_secure: true,
            smtp_host: "smtp.hostinger.com".to_string(),
            smtp_port: 465,
            smtp_secure: true,
            credentials: serde_json::json!({"demo": true}),
            signature: String::new(),
            status: "connected".to_string(),
            last_error: None,
            last_synced_at: Some(now - min),
            is_demo: true,
        },
    ];

    for a in accounts {
        vault.upsert_account(a)?;
    }

    let stripe_html = sanitize_email_html(
        r#"
    <div style="font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif; max-width: 560px; background: #ffffff; color: #0f172a; border-radius: 14px; border: 1px solid #e2e8f0; overflow: hidden;">
      <div style="padding: 22px 26px; background: #0b0d14; color: #f8fafc;">
        <div style="font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; color: #94a3b8;">Payout Settlement</div>
        <div style="font-size: 28px; font-weight: 700; margin-top: 6px; color: #d9b773;">$14,820.00 USD</div>
      </div>
      <div style="padding: 22px 26px;">
        <p style="margin: 0 0 14px; font-size: 14px; line-height: 1.6;">Your scheduled payout from <strong>Stripe Connect</strong> has been initiated to your linked settlement account.</p>
        <img src="https://local.UniversalMail/demo-assets/settlement-chart.svg" alt="7-day settlement volume" style="width: 100%; max-width: 500px; border-radius: 10px; margin: 12px 0;" />
        <table style="width: 100%; border-collapse: collapse; font-size: 13px; margin-top: 12px;">
          <tr><td style="padding: 8px 0; border-bottom: 1px solid #e2e8f0; color: #64748b;">Settlement ID</td><td style="padding: 8px 0; border-bottom: 1px solid #e2e8f0; text-align: right; font-weight: 600;">po_3Qx9umail991</td></tr>
          <tr><td style="padding: 8px 0; border-bottom: 1px solid #e2e8f0; color: #64748b;">Destination</td><td style="padding: 8px 0; border-bottom: 1px solid #e2e8f0; text-align: right; font-weight: 600;">Wise Business ****4419</td></tr>
          <tr><td style="padding: 8px 0; color: #64748b;">Expected Arrival</td><td style="padding: 8px 0; text-align: right; font-weight: 600; color: #059669;">Today, 18:00 UTC</td></tr>
        </table>
      </div>
    </div>
    "#,
    );

    let thread1_key = "demo-google:thread:launch-review".to_string();

    let make_msg = |id: &str,
                    folder: &str,
                    thread_key: Option<String>,
                    from_name: &str,
                    from_email: &str,
                    to: &str,
                    subject: &str,
                    snippet: &str,
                    body_text: &str,
                    body_html: String,
                    has_remote_images: bool,
                    is_unread: bool,
                    is_starred: bool,
                    snoozed_until: Option<i64>,
                    internal_date: i64,
                    attachments: Vec<AttachmentInput>| MessageInput {
        id: Some(id.to_string()),
        remote_uid: 0,
        remote_path: "INBOX".to_string(),
        folder: folder.to_string(),
        thread_key,
        rfc_message_id: None,
        in_reply_to: None,
        references_list: Vec::new(),
        from_name: from_name.to_string(),
        from_email: from_email.to_string(),
        to: vec![to.to_string()],
        cc: Vec::new(),
        subject: subject.to_string(),
        snippet: snippet.to_string(),
        body_text: body_text.to_string(),
        body_html_sanitized: body_html,
        has_remote_images,
        is_unread,
        is_starred,
        snoozed_until,
        internal_date,
        size_bytes: 0,
        is_demo: true,
        attachments,
    };

    vault.upsert_messages_batch(
        "demo-google",
        vec![
            make_msg(
                "demo-m1",
                "inbox",
                Some(thread1_key.clone()),
                "Sam Rivera",
                "sam@example.com",
                "alex@example.com",
                "Q4 Infrastructure Checklist Ready for Review",
                "Here is the initial infrastructure checklist before we send onboarding invites.",
                "Hi Alex, Here is the initial infrastructure checklist before we send onboarding invites.",
                sanitize_email_html("<p>Hi Alex,</p><p>Here is the initial infrastructure checklist before we send onboarding invites. All 3 firms passed DNS and webhook verification.</p><ul><li>Firm Alpha: DKIM + DMARC verified</li><li>Firm Beta: Checkout session live</li><li>Firm Gamma: Custom domain SSL active</li></ul>").html,
                false,
                false,
                false,
                None,
                now - 5 * hr,
                Vec::new(),
            ),
            make_msg(
                "demo-m2",
                "inbox",
                Some(thread1_key.clone()),
                "UniversalMail Contributors",
                "alex@example.com",
                "sam@example.com",
                "Re: Q4 Infrastructure Checklist Ready for Review",
                "Great. Confirm the payout ledger audit log is enabled before sending.",
                "Great. Confirm the payout ledger audit log is enabled before sending.",
                sanitize_email_html("<p>Great. Confirm the payout ledger audit log is enabled before sending.</p>").html,
                false,
                false,
                true,
                None,
                now - 3 * hr,
                Vec::new(),
            ),
            make_msg(
                "demo-m3",
                "inbox",
                Some(thread1_key),
                "Sam Rivera",
                "sam@example.com",
                "alex@example.com",
                "Re: Q4 Infrastructure Checklist Ready for Review",
                "Confirmed. Double-entry audit logs and rate limits are verified. Attached the final sign-off PDF.",
                "Confirmed. Double-entry audit logs and rate limits are verified. Attached the final sign-off PDF.",
                sanitize_email_html("<p>Confirmed. Double-entry audit logs and rate limits are verified.</p><p>Attached the final sign-off PDF for your review.</p>").html,
                false,
                true,
                true,
                None,
                now - 14 * min,
                vec![AttachmentInput {
                    id: Some("demo-att-1".to_string()),
                    filename: "Founding-Seats-Signoff-Q4.pdf".to_string(),
                    mime_type: "application/pdf".to_string(),
                    content_id: None,
                    is_inline: false,
                    data: b"%PDF-1.4\n% UniversalMail Demo Signoff Document\n".to_vec(),
                }],
            ),
            make_msg(
                "demo-m9",
                "inbox",
                None,
                "Wise Business",
                "noreply@wise.com",
                "alex@example.com",
                "USD Transfer Received: $6,400.00 from Acme Cloud Corp",
                "Your USD balance has been credited with $6,400.00. Reference: INV-2026-114.",
                "Your USD balance has been credited with $6,400.00. Reference: INV-2026-114.",
                sanitize_email_html("<p>Your USD balance has been credited with <strong>$6,400.00</strong>.</p><p>Reference: INV-2026-114.</p>").html,
                false,
                false,
                false,
                None,
                now - 3 * day,
                Vec::new(),
            ),
        ],
    )?;

    vault.upsert_messages_batch(
        "demo-hostinger",
        vec![
            make_msg(
                "demo-m4",
                "inbox",
                None,
                "Stripe Settlements",
                "payouts@stripe.com",
                "billing@example.com",
                "Payout of $14,820.00 USD is on the way",
                "Your scheduled payout from Stripe Connect has been initiated to Wise Business ****4419.",
                "Your scheduled payout from Stripe Connect ($14,820.00 USD) has been initiated to Wise Business ****4419.",
                stripe_html.html,
                stripe_html.has_remote_images,
                true,
                true,
                None,
                now - 38 * min,
                Vec::new(),
            ),
            make_msg(
                "demo-m5",
                "sent",
                None,
                "umail Billing",
                "billing@example.com",
                "accounts@clientfirm.io",
                "Invoice #LS-2026-089 Paid",
                "Thank you for settling Invoice #LS-2026-089. Your Release license is active.",
                "Thank you for settling Invoice #LS-2026-089.",
                sanitize_email_html("<p>Thank you for settling Invoice <strong>#LS-2026-089</strong>. Your Release license is active.</p>").html,
                false,
                false,
                false,
                None,
                now - 1 * day,
                Vec::new(),
            ),
        ],
    )?;

    vault.upsert_messages_batch(
        "demo-apple",
        vec![
            make_msg(
                "demo-m6",
                "inbox",
                None,
                "Apple Cloud Security",
                "security@apple.com",
                "Morgan@icloud.com",
                "New App-Specific Password generated for UniversalMail",
                "An app-specific password was created for your Apple ID to access iCloud Mail via IMAP.",
                "An app-specific password was created for your Apple ID.",
                sanitize_email_html("<p>An app-specific password was created for your Apple ID to access iCloud Mail via IMAP.</p><p>You can revoke it anytime at appleid.apple.com.</p>").html,
                false,
                true,
                false,
                None,
                now - 2 * hr,
                Vec::new(),
            ),
            make_msg(
                "demo-m10",
                "inbox",
                None,
                "Figma Billing",
                "billing@figma.com",
                "Morgan@icloud.com",
                "Receipt for Figma Organization Renewal",
                "Your monthly invoice for 4 Design seats is ready.",
                "Your monthly invoice for 4 Design seats is ready.",
                sanitize_email_html("<p>Your monthly invoice for 4 Design seats is ready.</p>").html,
                false,
                false,
                false,
                None,
                now - 5 * day,
                Vec::new(),
            ),
        ],
    )?;

    vault.upsert_messages_batch(
        "demo-outlook",
        vec![
            make_msg(
                "demo-m7",
                "inbox",
                None,
                "Daniel Vance (PropDesk)",
                "daniel@propdesk.co",
                "ops@propfirmstudios.com",
                "Website Redesign & Meta Ads Retainer Proposal",
                "We reviewed your portfolio and want to lock in the Q1 creative retainer for our funded trader brand.",
                "We reviewed your portfolio and want to lock in the Q1 creative retainer.",
                sanitize_email_html("<p>Hi Alex,</p><p>We reviewed your portfolio and want to lock in the Q1 creative retainer for our funded trader brand.</p><p>Can we schedule a 20-minute call tomorrow at 3 PM PKT?</p>").html,
                false,
                false,
                false,
                None,
                now - 1 * day - 2 * hr,
                Vec::new(),
            ),
            make_msg(
                "demo-m8",
                "archive",
                None,
                "Tariq Mahmood",
                "tariq@partneragency.com",
                "ops@propfirmstudios.com",
                "Follow-up: Q1 Media Buying Split",
                "Archiving until next Monday morning.",
                "Archiving until next Monday morning.",
                sanitize_email_html("<p>Archiving until next Monday morning.</p>").html,
                false,
                false,
                false,
                Some(now + 2 * hr),
                now - 2 * day,
                Vec::new(),
            ),
        ],
    )?;

    Ok(())
}
