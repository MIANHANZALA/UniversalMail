use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub color: &'static str,
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub imap_secure: bool,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
    pub smtp_secure: bool,
    pub auth_modes: &'static [&'static str],
    pub default_auth_mode: &'static str,
    pub setup_hint: &'static str,
}

pub static PROVIDER_PRESETS: &[ProviderPreset] = &[
    ProviderPreset {
        id: "google",
        name: "Google / Gmail",
        short_name: "Gmail",
        color: "#ea4335",
        imap_host: "imap.gmail.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "smtp.gmail.com",
        smtp_port: 465,
        smtp_secure: true,
        auth_modes: &["app_password", "oauth2"],
        default_auth_mode: "oauth2",
        setup_hint: "Upload your Desktop OAuth JSON once, then click Sign in with Google for each Gmail account (no email typing needed). Or use a 16-char Google App Password.",
    },
    ProviderPreset {
        id: "apple",
        name: "Apple iCloud Mail",
        short_name: "iCloud",
        color: "#60a5fa",
        imap_host: "imap.mail.me.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "smtp.mail.me.com",
        smtp_port: 587,
        smtp_secure: false,
        auth_modes: &["app_password"],
        default_auth_mode: "app_password",
        setup_hint: "Sign in at account.apple.com > Sign-In and Security > App-Specific Passwords, generate a password for UniversalMail, and enter your @icloud.com email.",
    },
    ProviderPreset {
        id: "outlook",
        name: "Outlook / Microsoft 365",
        short_name: "Outlook",
        color: "#0ea5e9",
        imap_host: "outlook.office365.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "smtp.office365.com",
        smtp_port: 587,
        smtp_secure: false,
        auth_modes: &["oauth2", "password"],
        default_auth_mode: "oauth2",
        setup_hint: "Microsoft requires OAuth 2.0 for Outlook/Hotmail/M365 IMAP & SMTP. Save your Azure Public Client ID once, then click Sign in with Microsoft.",
    },
    ProviderPreset {
        id: "hostinger",
        name: "Hostinger Mail",
        short_name: "Hostinger",
        color: "#a855f7",
        imap_host: "imap.hostinger.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "smtp.hostinger.com",
        smtp_port: 465,
        smtp_secure: true,
        auth_modes: &["password"],
        default_auth_mode: "password",
        setup_hint: "Enter your full Hostinger domain email (you@yourdomain.com) and your mailbox password. Uses SSL/TLS on ports 993 (IMAP) and 465 (SMTP).",
    },
    ProviderPreset {
        id: "zoho",
        name: "Zoho Mail",
        short_name: "Zoho",
        color: "#f59e0b",
        imap_host: "imappro.zoho.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "smtppro.zoho.com",
        smtp_port: 465,
        smtp_secure: true,
        auth_modes: &["password", "app_password"],
        default_auth_mode: "app_password",
        setup_hint: "Enable IMAP Access in Zoho Mail > Settings > Mail Accounts > IMAP, pick your Zoho region below, and use an Application-Specific Password if 2FA is on.",
    },
    ProviderPreset {
        id: "privateemail",
        name: "Namecheap PrivateEmail",
        short_name: "PrivateEmail",
        color: "#f97316",
        imap_host: "mail.privateemail.com",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "mail.privateemail.com",
        smtp_port: 465,
        smtp_secure: true,
        auth_modes: &["password"],
        default_auth_mode: "password",
        setup_hint: "Use your full domain email address and mailbox password.",
    },
    ProviderPreset {
        id: "custom",
        name: "Custom IMAP / SMTP",
        short_name: "IMAP",
        color: "#d4a853",
        imap_host: "",
        imap_port: 993,
        imap_secure: true,
        smtp_host: "",
        smtp_port: 465,
        smtp_secure: true,
        auth_modes: &["password"],
        default_auth_mode: "password",
        setup_hint: "Works with any standard IMAP/SMTP provider including cPanel, Fastmail, Proton Mail Bridge, or self-hosted mail servers.",
    },
];

pub fn get_provider_preset(provider_id: &str) -> &'static ProviderPreset {
    PROVIDER_PRESETS
        .iter()
        .find(|p| p.id == provider_id)
        .unwrap_or(&PROVIDER_PRESETS[PROVIDER_PRESETS.len() - 1])
}

pub fn detect_provider_from_email(email: &str) -> &'static str {
    let trimmed = email.trim().to_lowercase();
    let Some((_, domain)) = trimmed.split_once('@') else {
        return "custom";
    };
    match domain {
        "gmail.com" | "googlemail.com" => "google",
        "icloud.com" | "me.com" | "mac.com" => "apple",
        "outlook.com" | "hotmail.com" | "live.com" | "msn.com" => "outlook",
        "zoho.com" | "zohomail.com" | "zoho.eu" | "zoho.in" | "zoho.com.au" => "zoho",
        "privateemail.com" => "privateemail",
        _ => "custom",
    }
}
