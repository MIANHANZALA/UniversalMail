pub mod calendar;
pub mod db;
pub mod demo;
pub mod dpapi;
pub mod mail;
pub mod oauth;
pub mod providers;
pub mod sanitizer;

use crate::calendar::{
    create_calendar_event, delete_calendar_event_remote, parse_ics_events, rsvp_calendar_event,
    sync_account_calendar, update_calendar_event, CalendarAccountSyncStatus, CalendarEventPayload,
};
use crate::db::{
    AccountSummary, AppSettings, CalendarEventItem, ContactItem, FollowUpItem, LabelItem,
    MailRuleItem, MessageInput, MessageListResponse, QueryMessagesParams, SavedOAuthProviders,
    ScheduledSendItem, SnippetItem, ThreadMessage, UpsertAccountInput, VaultDb, VaultStats,
};
use crate::demo::load_demo_workspace;
use crate::dpapi::{get_process_memory_mb, hash_pin, verify_pin};
use crate::mail::{send_email_smtp, sync_account_imap, test_connection, SendEmailPayload, TestConnectionPayload, TestConnectionResult};
use crate::oauth::{start_loopback_oauth_flow, validate_oauth_endpoints};
use crate::providers::{detect_provider_from_email, get_provider_preset, ProviderPreset, PROVIDER_PRESETS};
use crate::sanitizer::sanitize_email_html;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use uuid::Uuid;

#[cfg(target_os = "windows")]
fn send_windows_notification(title: &str, body: &str) {
    use std::os::windows::process::CommandExt;
    let t = title.replace('\'', "").replace('"', "").replace('\n', " ");
    let b = body.replace('\'', "").replace('"', "").replace('\n', " ");
    std::thread::spawn(move || {
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; $n = New-Object System.Windows.Forms.NotifyIcon; $n.Icon = [System.Drawing.SystemIcons]::Information; $n.BalloonTipTitle = '{t}'; $n.BalloonTipText = '{b}'; $n.Visible = $true; $n.ShowBalloonTip(6000); Start-Sleep -Seconds 7; $n.Dispose()"
        );
        let _ = std::process::Command::new("powershell.exe")
            .creation_flags(0x08000000)
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .output();
    });
}

#[cfg(not(target_os = "windows"))]
fn send_windows_notification(_title: &str, _body: &str) {}

pub struct AppState {
    pub vault: Arc<VaultDb>,
    pub locked: Arc<AtomicBool>,
    pub active_syncs: Arc<Mutex<HashSet<String>>>,
}

fn require_unlocked(state: &AppState) -> Result<(), String> {
    if state.locked.load(Ordering::Relaxed) {
        return Err("UniversalMail is locked. Unlock with your PIN.".to_string());
    }
    Ok(())
}

fn emit_event(app: &AppHandle, payload: serde_json::Value) {
    let _ = app.emit("umail-event", payload);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResponse {
    pub csrf_token: &'static str,
    pub locked: bool,
    pub has_pin: bool,
    pub memory_mb: u64,
    pub providers: &'static [ProviderPreset],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapResponse {
    pub accounts: Vec<AccountSummary>,
    pub settings: AppSettings,
    pub stats: VaultStats,
    pub saved_oauth: SavedOAuthProviders,
    pub memory_mb: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectProviderResponse {
    pub provider: &'static str,
    pub preset: &'static ProviderPreset,
}

#[tauri::command]
fn cmd_session(state: State<'_, AppState>) -> SessionResponse {
    SessionResponse {
        csrf_token: "tauri-ipc",
        locked: state.locked.load(Ordering::Relaxed),
        has_pin: state.vault.get_raw_pin_hash().is_some(),
        memory_mb: get_process_memory_mb(),
        providers: PROVIDER_PRESETS,
    }
}

#[tauri::command]
fn cmd_unlock(state: State<'_, AppState>, pin: String) -> Result<serde_json::Value, String> {
    if let Some(pin_hash) = state.vault.get_raw_pin_hash() {
        if !verify_pin(&pin, &pin_hash) {
            return Err("Incorrect PIN".to_string());
        }
    }
    state.locked.store(false, Ordering::Relaxed);
    Ok(serde_json::json!({ "ok": true, "locked": false }))
}

#[tauri::command]
fn cmd_lock(state: State<'_, AppState>) -> serde_json::Value {
    if state.vault.get_raw_pin_hash().is_some() {
        state.locked.store(true, Ordering::Relaxed);
    }
    serde_json::json!({ "ok": true, "locked": state.locked.load(Ordering::Relaxed) })
}

#[tauri::command]
fn cmd_bootstrap(state: State<'_, AppState>) -> Result<BootstrapResponse, String> {
    require_unlocked(&state)?;
    Ok(BootstrapResponse {
        accounts: state.vault.list_accounts(),
        settings: state.vault.get_settings(),
        stats: state.vault.get_vault_stats(),
        saved_oauth: state.vault.list_saved_oauth_providers(),
        memory_mb: get_process_memory_mb(),
    })
}

#[tauri::command]
fn cmd_detect_provider(state: State<'_, AppState>, email: String) -> Result<DetectProviderResponse, String> {
    require_unlocked(&state)?;
    let pid = detect_provider_from_email(&email);
    Ok(DetectProviderResponse {
        provider: pid,
        preset: get_provider_preset(pid),
    })
}

#[tauri::command]
async fn cmd_test_connection(
    state: State<'_, AppState>,
    payload: TestConnectionPayload,
) -> Result<TestConnectionResult, String> {
    require_unlocked(&state)?;
    tauri::async_runtime::spawn_blocking(move || test_connection(&payload))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOAuthClientPayload {
    pub provider: Option<String>,
    pub json_text: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
}

#[tauri::command]
fn cmd_save_oauth_client(
    state: State<'_, AppState>,
    payload: SaveOAuthClientPayload,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let provider = if payload.provider.as_deref() == Some("outlook") {
        "outlook"
    } else {
        "google"
    };
    let mut client_id = payload.client_id.unwrap_or_default().trim().to_string();
    let mut client_secret = payload.client_secret.map(|s| s.trim().to_string());

    if let Some(jtext) = payload.json_text {
        let parsed: serde_json::Value =
            serde_json::from_str(&jtext).map_err(|_| "Invalid JSON file format".to_string())?;
        let cfg = parsed
            .get("installed")
            .or_else(|| parsed.get("web"))
            .unwrap_or(&parsed);
        let cid = cfg
            .get("client_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "JSON file does not contain client_id".to_string())?;
        let auth_uri = cfg.get("auth_uri").and_then(|v| v.as_str());
        let token_uri = cfg.get("token_uri").and_then(|v| v.as_str());
        validate_oauth_endpoints(provider, auth_uri, token_uri)?;
        client_id = cid.trim().to_string();
        client_secret = cfg
            .get("client_secret")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string());
    }

    let saved_oauth = state
        .vault
        .save_oauth_client(provider, &client_id, client_secret.as_deref())?;
    Ok(serde_json::json!({ "ok": true, "savedOAuth": saved_oauth }))
}

fn spawn_sync_for_account(vault: Arc<VaultDb>, active_syncs: Arc<Mutex<HashSet<String>>>, app: AppHandle, account_id: String) {
    {
        let mut set = active_syncs.lock().unwrap();
        if set.contains(&account_id) {
            return;
        }
        set.insert(account_id.clone());
    }

    tauri::async_runtime::spawn_blocking(move || {
        if let Some(acc) = vault.get_account_with_credentials(&account_id) {
            if !acc.summary.is_demo {
                vault.update_account_status(&account_id, "syncing", None);
                emit_event(
                    &app,
                    serde_json::json!({ "type": "account_status", "accountId": account_id, "status": "syncing" }),
                );
                match sync_account_imap(&vault, &acc, 40) {
                    Ok(count) => {
                        vault.update_account_status(&account_id, "connected", None);
                        emit_event(
                            &app,
                            serde_json::json!({ "type": "account_status", "accountId": account_id, "status": "connected" }),
                        );
                        emit_event(
                            &app,
                            serde_json::json!({ "type": "sync_complete", "accountId": account_id, "synced": count }),
                        );
                    }
                    Err(err) => {
                        vault.update_account_status(&account_id, "error", Some(&err));
                        emit_event(
                            &app,
                            serde_json::json!({ "type": "account_status", "accountId": account_id, "status": "error", "lastError": err }),
                        );
                    }
                }
            }
        }
        active_syncs.lock().unwrap().remove(&account_id);
    });
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectAccountPayload {
    pub provider: Option<String>,
    pub email: String,
    pub display_name: Option<String>,
    pub custom_label: Option<String>,
    pub color: Option<String>,
    pub auth_mode: Option<String>,
    pub imap_host: Option<String>,
    pub imap_port: Option<u16>,
    pub imap_secure: Option<bool>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_secure: Option<bool>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub skip_verify: Option<bool>,
}

#[tauri::command]
async fn cmd_connect_account(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ConnectAccountPayload,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let preset_id = payload
        .provider
        .as_deref()
        .unwrap_or_else(|| detect_provider_from_email(&payload.email));
    let preset = get_provider_preset(preset_id);

    let imap_host = payload
        .imap_host
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| preset.imap_host.to_string());
    let imap_port = payload.imap_port.unwrap_or(preset.imap_port);
    let imap_secure = payload.imap_secure.unwrap_or(preset.imap_secure);
    let smtp_host = payload
        .smtp_host
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| preset.smtp_host.to_string());
    let smtp_port = payload.smtp_port.unwrap_or(preset.smtp_port);
    let smtp_secure = payload.smtp_secure.unwrap_or(preset.smtp_secure);
    let auth_mode = payload
        .auth_mode
        .unwrap_or_else(|| preset.default_auth_mode.to_string());
    let creds = serde_json::json!({
        "username": payload.username.unwrap_or_else(|| payload.email.clone()),
        "password": payload.password.unwrap_or_default()
    });

    if !payload.skip_verify.unwrap_or(false) {
        let test_req = TestConnectionPayload {
            email: payload.email.clone(),
            provider: Some(preset.id.to_string()),
            auth_mode: Some(auth_mode.clone()),
            imap_host: imap_host.clone(),
            imap_port,
            smtp_host: smtp_host.clone(),
            smtp_port,
            smtp_secure: Some(smtp_secure),
            credentials: creds.clone(),
        };
        tauri::async_runtime::spawn_blocking(move || test_connection(&test_req))
            .await
            .map_err(|e| e.to_string())??;
    }

    let saved = state.vault.upsert_account(UpsertAccountInput {
        id: None,
        provider: preset.id.to_string(),
        email: payload.email.clone(),
        display_name: payload
            .display_name
            .unwrap_or_else(|| payload.email.split('@').next().unwrap_or("User").to_string()),
        custom_label: payload.custom_label.unwrap_or_else(|| payload.email.clone()),
        color: payload.color.unwrap_or_else(|| preset.color.to_string()),
        auth_mode,
        imap_host,
        imap_port,
        imap_secure,
        smtp_host,
        smtp_port,
        smtp_secure,
        credentials: creds,
        signature: String::new(),
        status: "connected".to_string(),
        last_error: None,
        last_synced_at: None,
        is_demo: false,
    })?;

    spawn_sync_for_account(
        Arc::clone(&state.vault),
        Arc::clone(&state.active_syncs),
        app,
        saved.id.clone(),
    );

    Ok(serde_json::json!({ "account": saved }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectOAuthPayload {
    pub provider: Option<String>,
    pub email: Option<String>,
    pub display_name: Option<String>,
    pub custom_label: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub auth_uri: Option<String>,
    pub token_uri: Option<String>,
}

#[tauri::command]
async fn cmd_connect_oauth(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: ConnectOAuthPayload,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let provider = if payload.provider.as_deref() == Some("outlook") {
        "outlook"
    } else {
        "google"
    };

    let (client_id, client_secret) = if let Some(cid) = payload.client_id.filter(|s| !s.trim().is_empty()) {
        let csec = payload.client_secret.filter(|s| !s.trim().is_empty());
        state.vault.save_oauth_client(provider, &cid, csec.as_deref())?;
        (cid, csec)
    } else {
        state
            .vault
            .get_oauth_client(provider)
            .ok_or_else(|| format!("Save your {provider} OAuth Client ID once first."))?
    };

    let auth_uri = payload.auth_uri.clone();
    let token_uri = payload.token_uri.clone();
    let p_str = provider.to_string();
    let cid_clone = client_id.clone();
    let csec_clone = client_secret.clone();

    let tokens = tauri::async_runtime::spawn_blocking(move || {
        start_loopback_oauth_flow(
            &p_str,
            &cid_clone,
            csec_clone.as_deref(),
            auth_uri.as_deref(),
            token_uri.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    let final_email = tokens
        .detected_email
        .clone()
        .or(payload.email)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Could not detect email from OAuth sign-in; enter your email first.".to_string())?;

    let final_name = tokens
        .detected_name
        .clone()
        .or(payload.display_name)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| final_email.split('@').next().unwrap_or("User").to_string());

    let preset = get_provider_preset(provider);
    let custom_label = payload
        .custom_label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{} ({})", preset.short_name, final_email.split('@').next().unwrap_or("mail")));

    let creds = serde_json::json!({
        "accessToken": tokens.access_token,
        "refreshToken": tokens.refresh_token,
        "expiresAt": tokens.expires_at,
        "tokenUri": tokens.token_uri,
        "clientId": tokens.client_id,
        "clientSecret": tokens.client_secret,
    });

    let saved = state.vault.upsert_account(UpsertAccountInput {
        id: None,
        provider: provider.to_string(),
        email: final_email,
        display_name: final_name,
        custom_label,
        color: preset.color.to_string(),
        auth_mode: "oauth2".to_string(),
        imap_host: preset.imap_host.to_string(),
        imap_port: preset.imap_port,
        imap_secure: preset.imap_secure,
        smtp_host: preset.smtp_host.to_string(),
        smtp_port: preset.smtp_port,
        smtp_secure: preset.smtp_secure,
        credentials: creds,
        signature: String::new(),
        status: "connected".to_string(),
        last_error: None,
        last_synced_at: None,
        is_demo: false,
    })?;

    spawn_sync_for_account(
        Arc::clone(&state.vault),
        Arc::clone(&state.active_syncs),
        app,
        saved.id.clone(),
    );

    Ok(serde_json::json!({
        "account": saved,
        "savedOAuth": state.vault.list_saved_oauth_providers()
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchItem {
    pub email: String,
    pub password: String,
    pub custom_label: Option<String>,
    pub provider: Option<String>,
    pub zoho_region: Option<String>,
}

#[tauri::command]
async fn cmd_connect_batch(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<BatchItem>,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let active_syncs = Arc::clone(&state.active_syncs);

    tauri::async_runtime::spawn_blocking(move || {
        let mut connected_count = 0usize;
        let mut failed: Vec<serde_json::Value> = Vec::new();
        for item in items.into_iter().take(25) {
            let email = item.email.trim().to_string();
            let password = item.password.trim().to_string();
            if email.is_empty() || password.is_empty() {
                continue;
            }
            let pid = item
                .provider
                .as_deref()
                .unwrap_or_else(|| detect_provider_from_email(&email));
            let preset = get_provider_preset(pid);
            let mut imap_host = preset.imap_host.to_string();
            let mut smtp_host = preset.smtp_host.to_string();
            if preset.id == "zoho" {
                if let Some(reg) = item.zoho_region.as_deref() {
                    if matches!(reg, "com" | "eu" | "in" | "com.au") {
                        imap_host = format!("imappro.zoho.{reg}");
                        smtp_host = format!("smtppro.zoho.{reg}");
                    }
                }
            }

            let auth_mode = if preset.default_auth_mode == "oauth2" {
                "app_password".to_string()
            } else {
                preset.default_auth_mode.to_string()
            };
            let creds = serde_json::json!({ "username": email, "password": password });
            let test_req = TestConnectionPayload {
                email: email.clone(),
                provider: Some(preset.id.to_string()),
                auth_mode: Some(auth_mode.clone()),
                imap_host: imap_host.clone(),
                imap_port: preset.imap_port,
                smtp_host: smtp_host.clone(),
                smtp_port: preset.smtp_port,
                smtp_secure: Some(preset.smtp_secure),
                credentials: creds.clone(),
            };
            match test_connection(&test_req) {
                Ok(_) => {
                    if let Ok(saved) = vault.upsert_account(UpsertAccountInput {
                        id: None,
                        provider: preset.id.to_string(),
                        email: email.clone(),
                        display_name: email.split('@').next().unwrap_or("User").to_string(),
                        custom_label: item
                            .custom_label
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| email.clone()),
                        color: preset.color.to_string(),
                        auth_mode,
                        imap_host,
                        imap_port: preset.imap_port,
                        imap_secure: preset.imap_secure,
                        smtp_host,
                        smtp_port: preset.smtp_port,
                        smtp_secure: preset.smtp_secure,
                        credentials: creds,
                        signature: String::new(),
                        status: "connected".to_string(),
                        last_error: None,
                        last_synced_at: None,
                        is_demo: false,
                    }) {
                        spawn_sync_for_account(
                            Arc::clone(&vault),
                            Arc::clone(&active_syncs),
                            app.clone(),
                            saved.id,
                        );
                        connected_count += 1;
                    }
                }
                Err(err) => {
                    failed.push(serde_json::json!({ "email": email, "error": err }));
                }
            }
        }
        serde_json::json!({ "connectedCount": connected_count, "failed": failed })
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountPatch {
    pub custom_label: Option<String>,
    pub color: Option<String>,
    pub signature: Option<String>,
}

#[tauri::command]
fn cmd_update_account(state: State<'_, AppState>, id: String, patch: AccountPatch) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.update_account_meta(
        &id,
        patch.custom_label.as_deref(),
        patch.color.as_deref(),
        patch.signature.as_deref(),
    )?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_delete_account(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.delete_account_completely(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_reorder_accounts(state: State<'_, AppState>, ordered_ids: Vec<String>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let accounts = state.vault.reorder_accounts(&ordered_ids);
    Ok(serde_json::json!({ "accounts": accounts }))
}

#[tauri::command]
fn cmd_sync_account(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    spawn_sync_for_account(Arc::clone(&state.vault), Arc::clone(&state.active_syncs), app, id);
    Ok(serde_json::json!({ "started": true }))
}

#[tauri::command]
fn cmd_sync_all(app: AppHandle, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    for acc in state.vault.list_accounts() {
        if !acc.is_demo {
            spawn_sync_for_account(
                Arc::clone(&state.vault),
                Arc::clone(&state.active_syncs),
                app.clone(),
                acc.id,
            );
        }
    }
    Ok(serde_json::json!({ "started": true }))
}

#[tauri::command]
fn cmd_query_messages(
    state: State<'_, AppState>,
    params: QueryMessagesParams,
) -> Result<MessageListResponse, String> {
    require_unlocked(&state)?;
    state.vault.query_messages(&params)
}

#[tauri::command]
fn cmd_get_thread(
    state: State<'_, AppState>,
    thread_key: String,
    load_images: Option<bool>,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let messages: Vec<ThreadMessage> = state
        .vault
        .get_thread_messages(&thread_key, load_images.unwrap_or(false))?;
    Ok(serde_json::json!({ "messages": messages }))
}

#[tauri::command]
fn cmd_message_action(
    state: State<'_, AppState>,
    message_ids: Vec<String>,
    action: String,
    snooze_hours: Option<f64>,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    match action.as_str() {
        "archive" => state
            .vault
            .set_message_flags(&message_ids, Some("archive"), None, None, Some(None))?,
        "trash" => state
            .vault
            .set_message_flags(&message_ids, Some("trash"), None, None, Some(None))?,
        "spam" => state
            .vault
            .set_message_flags(&message_ids, Some("spam"), None, None, Some(None))?,
        "restore" => state
            .vault
            .set_message_flags(&message_ids, Some("inbox"), None, None, Some(None))?,
        "markRead" => state
            .vault
            .set_message_flags(&message_ids, None, Some(false), None, None)?,
        "markUnread" => state
            .vault
            .set_message_flags(&message_ids, None, Some(true), None, None)?,
        "star" => state
            .vault
            .set_message_flags(&message_ids, None, None, Some(true), None)?,
        "unstar" => state
            .vault
            .set_message_flags(&message_ids, None, None, Some(false), None)?,
        "snooze" => {
            let hrs = snooze_hours.unwrap_or(4.0);
            let wake_at = chrono::Utc::now().timestamp_millis() + (hrs * 3_600_000.0) as i64;
            state
                .vault
                .set_message_flags(&message_ids, Some("archive"), None, None, Some(Some(wake_at)))?;
        }
        "delete" => state.vault.delete_messages_permanently(&message_ids)?,
        _ => return Err(format!("Unsupported action: {action}")),
    }
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_trust_sender(state: State<'_, AppState>, email: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.trust_sender(&email);
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_save_attachment(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let Some((filename, _mime, data)) = state.vault.get_attachment_decrypted(&id)? else {
        return Err("Attachment not found".to_string());
    };
    let clean_name = PathBuf::from(&filename)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "attachment.bin".to_string());
    let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    let downloads = PathBuf::from(home).join("Downloads");
    fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;
    let mut dest = downloads.join(&clean_name);
    if dest.exists() {
        let ts = chrono::Utc::now().timestamp();
        dest = downloads.join(format!("{ts}-{clean_name}"));
    }
    fs::write(&dest, &data).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({
        "ok": true,
        "filename": clean_name,
        "savedPath": dest.to_string_lossy().to_string()
    }))
}

#[tauri::command]
async fn cmd_send_email(state: State<'_, AppState>, payload: SendEmailPayload) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let acc = state
        .vault
        .get_account_with_credentials(&payload.account_id)
        .ok_or_else(|| "Sender account not found".to_string())?;
    if acc.summary.is_demo {
        return Err("Demo account cannot send real emails. Connect a real account first.".to_string());
    }
    let vault = Arc::clone(&state.vault);
    tauri::async_runtime::spawn_blocking(move || send_email_smtp(&vault, &acc, &payload))
        .await
        .map_err(|e| e.to_string())??;
    Ok(serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftPayload {
    pub account_id: String,
    pub draft_id: Option<String>,
    pub to: Option<Vec<String>>,
    pub cc: Option<Vec<String>>,
    pub subject: Option<String>,
    pub body_text: Option<String>,
    pub body_html: Option<String>,
    pub in_reply_to: Option<String>,
}

#[tauri::command]
fn cmd_save_draft(state: State<'_, AppState>, payload: DraftPayload) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let acc = state
        .vault
        .get_account_with_credentials(&payload.account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    let draft_id = payload.draft_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let body_text = payload.body_text.unwrap_or_default();
    let html_src = payload.body_html.unwrap_or_else(|| body_text.clone());
    let san = sanitize_email_html(&html_src);

    state.vault.upsert_messages_batch(
        &acc.summary.id,
        vec![MessageInput {
            id: Some(draft_id.clone()),
            remote_uid: 0,
            remote_path: "Drafts".to_string(),
            folder: "drafts".to_string(),
            thread_key: None,
            rfc_message_id: None,
            in_reply_to: payload.in_reply_to,
            references_list: Vec::new(),
            from_name: acc.summary.display_name,
            from_email: acc.summary.email,
            to: payload.to.unwrap_or_default(),
            cc: payload.cc.unwrap_or_default(),
            subject: payload.subject.unwrap_or_else(|| "(no subject)".to_string()),
            snippet: body_text.chars().take(180).collect(),
            body_text,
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
    Ok(serde_json::json!({ "ok": true, "draftId": draft_id }))
}

#[tauri::command]
fn cmd_contacts(state: State<'_, AppState>, q: Option<String>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let contacts: Vec<ContactItem> = state.vault.list_contacts(q.as_deref().unwrap_or(""));
    Ok(serde_json::json!({ "contacts": contacts }))
}

#[tauri::command]
fn cmd_save_settings(
    state: State<'_, AppState>,
    mut patch: serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    if let Some(new_pin_val) = patch.remove("newPin") {
        let pin_str = new_pin_val.as_str().unwrap_or("");
        if pin_str.trim().is_empty() {
            patch.insert("pinHash".to_string(), serde_json::Value::Null);
            state.locked.store(false, Ordering::Relaxed);
        } else {
            let hashed = hash_pin(pin_str.trim())?;
            patch.insert("pinHash".to_string(), serde_json::Value::String(hashed));
        }
    }
    let settings = state.vault.save_settings(&patch)?;
    Ok(serde_json::json!({ "settings": settings }))
}

#[tauri::command]
fn cmd_query_calendar_events(
    state: State<'_, AppState>,
    start_ms: i64,
    end_ms: i64,
    account_id: Option<String>,
) -> Result<Vec<CalendarEventItem>, String> {
    require_unlocked(&state)?;
    state
        .vault
        .query_calendar_events(start_ms, end_ms, account_id.as_deref())
}

#[tauri::command]
async fn cmd_sync_calendars(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: Option<String>,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
) -> Result<Vec<CalendarAccountSyncStatus>, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let now = chrono::Utc::now().timestamp_millis();
    let w_start = start_ms.unwrap_or(now - 30 * 86_400_000);
    let w_end = end_ms.unwrap_or(now + 90 * 86_400_000);

    let results = tauri::async_runtime::spawn_blocking(move || {
        let accounts = vault.list_accounts();
        let target_ids: Vec<String> = accounts
            .into_iter()
            .filter(|a| match &account_id {
                Some(id) if !id.is_empty() && id != "all" => &a.id == id,
                _ => true,
            })
            .map(|a| a.id)
            .collect();

        let mut handles = Vec::new();
        for id in target_ids {
            let v = Arc::clone(&vault);
            handles.push(std::thread::spawn(move || {
                if let Some(full) = v.get_account_with_credentials(&id) {
                    Some(sync_account_calendar(&v, &full, w_start, w_end))
                } else {
                    None
                }
            }));
        }
        let mut out = Vec::new();
        for h in handles {
            if let Ok(Some(st)) = h.join() {
                out.push(st);
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?;

    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(results)
}

#[tauri::command]
async fn cmd_create_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    payload: CalendarEventPayload,
) -> Result<CalendarEventItem, String> {
    require_unlocked(&state)?;
    if payload.title.trim().is_empty() {
        return Err("Event title is required".to_string());
    }
    let vault = Arc::clone(&state.vault);
    let acc = vault
        .get_account_with_credentials(&payload.account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    let created = tauri::async_runtime::spawn_blocking(move || {
        create_calendar_event(&vault, &acc, &payload)
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(created)
}

#[tauri::command]
async fn cmd_update_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
    payload: CalendarEventPayload,
) -> Result<CalendarEventItem, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let existing = vault
        .get_calendar_event(&event_id)?
        .ok_or_else(|| "Calendar event not found".to_string())?;
    let acc = vault
        .get_account_with_credentials(&existing.account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    let updated = tauri::async_runtime::spawn_blocking(move || {
        update_calendar_event(&vault, &acc, &existing, &payload)
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(updated)
}

#[tauri::command]
async fn cmd_delete_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let existing = vault
        .get_calendar_event(&event_id)?
        .ok_or_else(|| "Calendar event not found".to_string())?;
    let acc = vault
        .get_account_with_credentials(&existing.account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        delete_calendar_event_remote(&vault, &acc, &existing)
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
async fn cmd_rsvp_calendar_event(
    app: AppHandle,
    state: State<'_, AppState>,
    event_id: String,
    response: String,
) -> Result<CalendarEventItem, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let existing = vault
        .get_calendar_event(&event_id)?
        .ok_or_else(|| "Calendar event not found".to_string())?;
    let acc = vault
        .get_account_with_credentials(&existing.account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    let updated = tauri::async_runtime::spawn_blocking(move || {
        rsvp_calendar_event(&vault, &acc, &existing, &response)
    })
    .await
    .map_err(|e| e.to_string())??;
    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(updated)
}

#[tauri::command]
async fn cmd_connect_calendar_oauth(
    app: AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let acc = vault
        .get_account_with_credentials(&account_id)
        .ok_or_else(|| "Account not found".to_string())?;
    let provider = acc.summary.provider.clone();
    if provider != "google" && provider != "outlook" {
        return Err("Only Google and Outlook require OAuth calendar authorization".to_string());
    }

    let (client_id, client_secret) = {
        let from_acc_id = acc
            .credentials
            .get("clientId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());
        let from_acc_sec = acc
            .credentials
            .get("clientSecret")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty());
        if let Some(cid) = from_acc_id {
            (cid, from_acc_sec)
        } else {
            vault
                .get_oauth_client(&provider)
                .ok_or_else(|| format!("Missing saved OAuth Client ID for {provider}"))?
        }
    };

    let oauth_provider = if provider == "outlook" {
        "outlook_calendar".to_string()
    } else {
        "google".to_string()
    };
    let token_res = tauri::async_runtime::spawn_blocking(move || {
        start_loopback_oauth_flow(
            &oauth_provider,
            &client_id,
            client_secret.as_deref(),
            None,
            None,
        )
    })
    .await
    .map_err(|e| e.to_string())??;

    let mut updated_creds = acc.credentials.clone();
    if provider == "outlook" {
        updated_creds["calendarAccessToken"] = serde_json::Value::String(token_res.access_token);
        if let Some(rt) = token_res.refresh_token {
            updated_creds["calendarRefreshToken"] = serde_json::Value::String(rt);
        }
        updated_creds["calendarExpiresAt"] = serde_json::Value::Number(token_res.expires_at.into());
    } else {
        updated_creds["accessToken"] = serde_json::Value::String(token_res.access_token);
        if let Some(rt) = token_res.refresh_token {
            updated_creds["refreshToken"] = serde_json::Value::String(rt);
        }
        updated_creds["expiresAt"] = serde_json::Value::Number(token_res.expires_at.into());
    }
    vault.update_account_credentials(&account_id, &updated_creds)?;

    // Immediately sync this account's calendar after consent
    let v_sync = Arc::clone(&vault);
    let acc_id_sync = account_id.clone();
    let sync_status = tauri::async_runtime::spawn_blocking(move || {
        let now = chrono::Utc::now().timestamp_millis();
        if let Some(full) = v_sync.get_account_with_credentials(&acc_id_sync) {
            Some(sync_account_calendar(
                &v_sync,
                &full,
                now - 30 * 86_400_000,
                now + 90 * 86_400_000,
            ))
        } else {
            None
        }
    })
    .await
    .map_err(|e| e.to_string())?;

    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(serde_json::json!({ "ok": true, "sync": sync_status }))
}

#[tauri::command]
async fn cmd_import_ics_attachment(
    app: AppHandle,
    state: State<'_, AppState>,
    attachment_id: String,
    account_id: Option<String>,
) -> Result<Vec<CalendarEventItem>, String> {
    require_unlocked(&state)?;
    let vault = Arc::clone(&state.vault);
    let Some((_, _, data)) = vault.get_attachment_decrypted(&attachment_id)? else {
        return Err("Attachment not found".to_string());
    };
    let ics_text = String::from_utf8_lossy(&data).to_string();
    let parsed = parse_ics_events(&ics_text, "");
    if parsed.is_empty() {
        return Err("No valid calendar event found inside this .ics file".to_string());
    }
    let target_account_id = match account_id {
        Some(id) if !id.is_empty() => id,
        _ => vault
            .list_accounts()
            .into_iter()
            .next()
            .map(|a| a.id)
            .ok_or_else(|| "Connect an account first".to_string())?,
    };
    let acc = vault
        .get_account_with_credentials(&target_account_id)
        .ok_or_else(|| "Target account not found".to_string())?;

    let created = tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        for ev in parsed {
            let payload = CalendarEventPayload {
                account_id: acc.summary.id.clone(),
                title: ev.title,
                description: Some(ev.description),
                location: Some(ev.location),
                start_ms: ev.start_ms,
                end_ms: ev.end_ms,
                all_day: Some(ev.all_day),
                attendees: Some(ev.attendees.into_iter().map(|a| a.email).collect()),
            };
            if let Ok(item) = create_calendar_event(&vault, &acc, &payload) {
                out.push(item);
            }
        }
        out
    })
    .await
    .map_err(|e| e.to_string())?;

    emit_event(&app, serde_json::json!({ "type": "calendar_synced" }));
    Ok(created)
}

#[tauri::command]
fn cmd_toggle_vip(state: State<'_, AppState>, email: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let is_vip = state.vault.toggle_vip_sender(&email)?;
    Ok(serde_json::json!({ "ok": true, "isVip": is_vip }))
}

#[tauri::command]
fn cmd_set_category(
    state: State<'_, AppState>,
    message_ids: Vec<String>,
    category: String,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.set_message_category(&message_ids, &category)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
async fn cmd_unsubscribe(
    state: State<'_, AppState>,
    url: Option<String>,
    mailto: Option<String>,
    account_id: Option<String>,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    if let Some(u) = url.filter(|s| s.starts_with("https://") || s.starts_with("http://")) {
        let u_clone = u.clone();
        let post_ok = tauri::async_runtime::spawn_blocking(move || {
            let client = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .ok()?;
            let res = client
                .post(&u_clone)
                .header("Content-Type", "application/x-www-form-urlencoded")
                .body("List-Unsubscribe=One-Click")
                .send()
                .ok()?;
            Some(res.status().is_success())
        })
        .await
        .ok()
        .flatten()
        .unwrap_or(false);

        if post_ok {
            return Ok(serde_json::json!({ "ok": true, "method": "one-click-post" }));
        }
        let _ = open::that(&u);
        return Ok(serde_json::json!({ "ok": true, "method": "opened-browser" }));
    }

    if let Some(m) = mailto.filter(|s| s.contains('@')) {
        let to_addr = m.split('?').next().unwrap_or(&m).trim().to_string();
        let vault = Arc::clone(&state.vault);
        let acc = account_id
            .and_then(|id| vault.get_account_with_credentials(&id))
            .or_else(|| {
                vault
                    .list_accounts()
                    .into_iter()
                    .next()
                    .and_then(|a| vault.get_account_with_credentials(&a.id))
            })
            .ok_or_else(|| "No account available to send unsubscribe request".to_string())?;
        let payload = SendEmailPayload {
            account_id: acc.summary.id.clone(),
            to: vec![to_addr.clone()],
            cc: None,
            bcc: None,
            subject: "Unsubscribe".to_string(),
            body_text: Some("Please unsubscribe me from this mailing list.".to_string()),
            body_html: None,
            in_reply_to: None,
            attachments: None,
        };
        tauri::async_runtime::spawn_blocking(move || send_email_smtp(&vault, &acc, &payload))
            .await
            .map_err(|e| e.to_string())??;
        return Ok(serde_json::json!({ "ok": true, "method": "mailto-sent" }));
    }

    Err("No unsubscribe link or address found on this message".to_string())
}

#[tauri::command]
fn cmd_create_follow_up(
    state: State<'_, AppState>,
    account_id: String,
    thread_key: String,
    subject: String,
    recipient: String,
    days: i64,
) -> Result<FollowUpItem, String> {
    require_unlocked(&state)?;
    state
        .vault
        .create_follow_up(&account_id, &thread_key, &subject, &recipient, days)
}

#[tauri::command]
fn cmd_list_follow_ups(state: State<'_, AppState>) -> Result<Vec<FollowUpItem>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.list_follow_ups())
}

#[tauri::command]
fn cmd_cancel_follow_up(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.cancel_follow_up(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_list_snippets(state: State<'_, AppState>) -> Result<Vec<SnippetItem>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.list_snippets())
}

#[tauri::command]
fn cmd_upsert_snippet(
    state: State<'_, AppState>,
    shortcut: String,
    title: String,
    body: String,
) -> Result<SnippetItem, String> {
    require_unlocked(&state)?;
    state.vault.upsert_snippet(&shortcut, &title, &body)
}

#[tauri::command]
fn cmd_delete_snippet(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.delete_snippet(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_schedule_send(
    state: State<'_, AppState>,
    payload: SendEmailPayload,
    send_at: i64,
) -> Result<ScheduledSendItem, String> {
    require_unlocked(&state)?;
    let to_preview = payload.to.first().cloned().unwrap_or_default();
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    state.vault.create_scheduled_send(
        &payload.account_id,
        &json,
        send_at,
        &to_preview,
        &payload.subject,
    )
}

#[tauri::command]
fn cmd_list_scheduled_sends(state: State<'_, AppState>) -> Result<Vec<ScheduledSendItem>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.list_scheduled_sends())
}

#[tauri::command]
fn cmd_cancel_scheduled_send(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.cancel_scheduled_send(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_list_labels(state: State<'_, AppState>) -> Result<Vec<LabelItem>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.list_labels())
}

#[tauri::command]
fn cmd_create_label(state: State<'_, AppState>, name: String, color: String) -> Result<LabelItem, String> {
    require_unlocked(&state)?;
    state.vault.create_label(&name, &color)
}

#[tauri::command]
fn cmd_delete_label(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.delete_label(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_toggle_message_label(
    state: State<'_, AppState>,
    message_id: String,
    label_id: String,
) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let attached = state.vault.toggle_message_label(&message_id, &label_id)?;
    Ok(serde_json::json!({ "ok": true, "attached": attached, "labelIds": state.vault.get_message_label_ids(&message_id) }))
}

#[tauri::command]
fn cmd_get_message_labels(state: State<'_, AppState>, message_id: String) -> Result<Vec<String>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.get_message_label_ids(&message_id))
}

#[tauri::command]
fn cmd_list_rules(state: State<'_, AppState>) -> Result<Vec<MailRuleItem>, String> {
    require_unlocked(&state)?;
    Ok(state.vault.list_rules())
}

#[tauri::command]
fn cmd_create_rule(
    state: State<'_, AppState>,
    name: String,
    match_field: String,
    match_value: String,
    action_category: String,
    action_label_id: String,
    action_archive: bool,
    action_mark_read: bool,
) -> Result<MailRuleItem, String> {
    require_unlocked(&state)?;
    let rule = state.vault.create_rule(
        &name,
        &match_field,
        &match_value,
        &action_category,
        &action_label_id,
        action_archive,
        action_mark_read,
    )?;
    let _ = state.vault.apply_rules_to_all_messages();
    Ok(rule)
}

#[tauri::command]
fn cmd_delete_rule(state: State<'_, AppState>, id: String) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.delete_rule(&id)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_open_external_url(url: String) -> Result<serde_json::Value, String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("mailto:"))
    {
        return Err("Only http, https, and mailto links can be opened externally".to_string());
    }
    open::that(trimmed).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_set_zoom(window: tauri::WebviewWindow, factor: f64) -> Result<serde_json::Value, String> {
    let clamped = factor.clamp(0.75, 1.5);
    window.set_zoom(clamped).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({ "ok": true, "factor": clamped }))
}

#[tauri::command]
fn cmd_run_rules_now(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let count = state.vault.apply_rules_to_all_messages()?;
    Ok(serde_json::json!({ "ok": true, "affected": count }))
}

#[tauri::command]
fn cmd_export_vault_backup(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    let path = state.vault.export_vault_backup()?;
    Ok(serde_json::json!({ "ok": true, "path": path }))
}

#[tauri::command]
fn cmd_load_demo(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    load_demo_workspace(&state.vault)?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
fn cmd_clear_demo(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    require_unlocked(&state)?;
    state.vault.clear_demo_data();
    Ok(serde_json::json!({ "ok": true }))
}

pub fn run() {
    let vault = Arc::new(VaultDb::open(None, None).expect("Failed to initialize UniversalMail vault"));
    if std::env::var("UNIVERSALMAIL_DEMO").as_deref() == Ok("1") && vault.list_accounts().is_empty() {
        let _ = load_demo_workspace(&vault);
    }
    if let Ok(th) = std::env::var("UNIVERSALMAIL_THEME") {
        if th == "dark" || th == "light" {
            if let Some(map) = serde_json::json!({ "theme": th }).as_object() {
                let _ = vault.save_settings(map);
            }
        }
    }
    let locked = Arc::new(AtomicBool::new(vault.get_raw_pin_hash().is_some()));
    let active_syncs = Arc::new(Mutex::new(HashSet::new()));

    let state = AppState {
        vault: Arc::clone(&vault),
        locked: Arc::clone(&locked),
        active_syncs: Arc::clone(&active_syncs),
    };

    tauri::Builder::default()
        .manage(state)
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(move |app| {
            // Native Windows System Tray
            let open_i = MenuItem::with_id(app, "open", "Open UniversalMail", true, None::<&str>)?;
            let cal_i = MenuItem::with_id(app, "calendar", "Unified Calendar", true, None::<&str>)?;
            let sync_i = MenuItem::with_id(app, "sync", "Sync All Now", true, None::<&str>)?;
            let quit_i = MenuItem::with_id(app, "quit", "Quit UniversalMail", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&open_i, &cal_i, &sync_i, &quit_i])?;

            let v_tray = Arc::clone(&vault);
            let syncs_tray = Arc::clone(&active_syncs);
            let mut tray_builder = TrayIconBuilder::new()
                .menu(&tray_menu)
                .tooltip("UniversalMail - Encrypted Local Mail & Calendar")
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                    "calendar" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                        emit_event(app, serde_json::json!({ "type": "open_calendar" }));
                    }
                    "sync" => {
                        for acc in v_tray.list_accounts() {
                            if !acc.is_demo {
                                spawn_sync_for_account(
                                    Arc::clone(&v_tray),
                                    Arc::clone(&syncs_tray),
                                    app.clone(),
                                    acc.id,
                                );
                            }
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.unminimize();
                            let _ = w.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app);

            let handle = app.handle().clone();
            let v = Arc::clone(&vault);
            let l = Arc::clone(&locked);
            let syncs = Arc::clone(&active_syncs);

            std::thread::spawn(move || {
                let mut tick = 0u64;
                let mut notified_meetings: HashSet<String> = HashSet::new();
                loop {
                    std::thread::sleep(Duration::from_secs(15));
                    tick += 1;
                    if l.load(Ordering::Relaxed) {
                        continue;
                    }
                    let now_ms = chrono::Utc::now().timestamp_millis();
                    let settings = v.get_settings();

                    // 1. Snooze wakeups
                    let woken = v.wake_expired_snoozes(now_ms);
                    if !woken.is_empty() {
                        emit_event(&handle, serde_json::json!({ "type": "snooze_wakeup", "count": woken.len() }));
                    }

                    // 2. Follow-Up Radar checks
                    let due_followups = v.process_due_follow_ups(now_ms);
                    for fu in due_followups {
                        emit_event(
                            &handle,
                            serde_json::json!({
                                "type": "followup_due",
                                "subject": fu.subject,
                                "recipient": fu.recipient,
                                "threadKey": fu.thread_key
                            }),
                        );
                        if settings.desktop_notifications {
                            send_windows_notification(
                                "Follow-Up Reminder",
                                &format!("No reply from {}: {}", fu.recipient, fu.subject),
                            );
                        }
                    }

                    // 3. Scheduled Sends processor
                    let due_sends = v.get_due_scheduled_sends(now_ms);
                    for (sid, acc_id, payload_json) in due_sends {
                        if let (Some(acc), Ok(payload)) = (
                            v.get_account_with_credentials(&acc_id),
                            serde_json::from_str::<SendEmailPayload>(&payload_json),
                        ) {
                            match send_email_smtp(&v, &acc, &payload) {
                                Ok(_) => {
                                    v.mark_scheduled_send_status(&sid, "sent", None);
                                    emit_event(
                                        &handle,
                                        serde_json::json!({ "type": "scheduled_sent", "subject": payload.subject }),
                                    );
                                }
                                Err(err) => {
                                    v.mark_scheduled_send_status(&sid, "failed", Some(&err));
                                }
                            }
                        } else {
                            v.mark_scheduled_send_status(&sid, "failed", Some("Account or payload missing"));
                        }
                    }

                    // 4. 10-minute Unified Calendar meeting alerts
                    if let Ok(upcoming) = v.query_calendar_events(now_ms, now_ms + 600_000, None) {
                        for ev in upcoming {
                            if ev.all_day || ev.start_ms < now_ms - 60_000 {
                                continue;
                            }
                            let key = format!("{}:{}", ev.id, ev.start_ms);
                            if notified_meetings.insert(key) {
                                let mins = ((ev.start_ms - now_ms).max(0) / 60_000) + 1;
                                emit_event(
                                    &handle,
                                    serde_json::json!({
                                        "type": "meeting_alert",
                                        "id": ev.id,
                                        "title": ev.title,
                                        "minutes": mins,
                                        "meetingUrl": ev.meeting_url,
                                        "accountLabel": ev.account_label
                                    }),
                                );
                                if settings.desktop_notifications {
                                    send_windows_notification(
                                        &format!("Meeting in {mins} min"),
                                        &format!("{} ({})", ev.title, ev.account_label),
                                    );
                                }
                            }
                        }
                    }

                    // 5. RAM telemetry
                    emit_event(
                        &handle,
                        serde_json::json!({ "type": "telemetry", "memoryMb": get_process_memory_mb() }),
                    );

                    // 6. Periodic background mail sync
                    let every_n = match settings.sync_profile.as_str() {
                        "battery" => 8,
                        "balanced" => 3,
                        _ => 1,
                    };
                    if tick % every_n == 0 {
                        for acc in v.list_accounts() {
                            if !acc.is_demo {
                                spawn_sync_for_account(
                                    Arc::clone(&v),
                                    Arc::clone(&syncs),
                                    handle.clone(),
                                    acc.id,
                                );
                            }
                        }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cmd_session,
            cmd_unlock,
            cmd_lock,
            cmd_bootstrap,
            cmd_detect_provider,
            cmd_test_connection,
            cmd_save_oauth_client,
            cmd_connect_account,
            cmd_connect_oauth,
            cmd_connect_batch,
            cmd_update_account,
            cmd_delete_account,
            cmd_reorder_accounts,
            cmd_sync_account,
            cmd_sync_all,
            cmd_query_messages,
            cmd_get_thread,
            cmd_message_action,
            cmd_trust_sender,
            cmd_save_attachment,
            cmd_send_email,
            cmd_save_draft,
            cmd_contacts,
            cmd_save_settings,
            cmd_load_demo,
            cmd_clear_demo,
            cmd_query_calendar_events,
            cmd_sync_calendars,
            cmd_create_calendar_event,
            cmd_update_calendar_event,
            cmd_delete_calendar_event,
            cmd_rsvp_calendar_event,
            cmd_connect_calendar_oauth,
            cmd_import_ics_attachment,
            cmd_toggle_vip,
            cmd_set_category,
            cmd_unsubscribe,
            cmd_create_follow_up,
            cmd_list_follow_ups,
            cmd_cancel_follow_up,
            cmd_list_snippets,
            cmd_upsert_snippet,
            cmd_delete_snippet,
            cmd_schedule_send,
            cmd_list_scheduled_sends,
            cmd_cancel_scheduled_send,
            cmd_export_vault_backup,
            cmd_list_labels,
            cmd_create_label,
            cmd_delete_label,
            cmd_toggle_message_label,
            cmd_get_message_labels,
            cmd_list_rules,
            cmd_create_rule,
            cmd_delete_rule,
            cmd_run_rules_now,
            cmd_set_zoom,
            cmd_open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("error while running UniversalMail");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dpapi::{decrypt_data, encrypt_data, init_master_key, protect_with_dpapi, unprotect_with_dpapi};
    use crate::sanitizer::activate_remote_images;
    use std::time::Instant;

    #[test]
    fn rust_vault_security_and_scale_checks() {
        let temp_root = std::env::temp_dir().join(format!("UniversalMail-rust-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_root).unwrap();

        // 1. DPAPI + AES-256-GCM + PIN
        let raw_secret = b"dpapi-seal-check-32bytes-0123456";
        let sealed = protect_with_dpapi(raw_secret).unwrap();
        let unsealed = unprotect_with_dpapi(&sealed).unwrap();
        assert_eq!(unsealed, raw_secret);

        let mk = init_master_key(Some(&temp_root)).unwrap();
        let env = encrypt_data(b"sensitive-email-body", "msg:1:html", &mk).unwrap();
        assert_eq!(decrypt_data(&env, "msg:1:html", &mk).unwrap(), b"sensitive-email-body");
        assert!(decrypt_data(&env, "msg:2:html", &mk).is_err());

        let mut tampered = env.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(decrypt_data(&tampered, "msg:1:html", &mk).is_err());

        let ph = hash_pin("2468").unwrap();
        assert!(verify_pin("2468", &ph));
        assert!(!verify_pin("9999", &ph));

        // 2. OAuth endpoint pinning
        assert!(validate_oauth_endpoints("google", Some("https://accounts.google.com/o/oauth2/v2/auth"), Some("https://evil.example/token")).is_err());
        assert!(validate_oauth_endpoints("google", None, None).is_ok());
        assert!(validate_oauth_endpoints("outlook", None, None).is_ok());

        // 3. HTML sanitizer & Load Images
        let dirty = r#"<p onclick="evil()">Hi</p><script>steal()</script><a href="javascript:alert(1)">Bad</a><div style="background:url(https://tracker.evil/bg.png);color:#111">Text</div><img src="https://cdn.example.com/logo.png" alt="Logo" />"#;
        let san = sanitize_email_html(dirty);
        assert!(san.has_remote_images);
        assert!(!san.html.contains("<script"));
        assert!(!san.html.contains("onclick"));
        assert!(!san.html.contains("javascript:"));
        assert!(!san.html.contains("tracker.evil"));
        assert!(san.html.contains(r#"data-remote-src="https://cdn.example.com/logo.png""#));
        let activated = activate_remote_images(&san.html);
        assert!(activated.contains(r#"src="https://cdn.example.com/logo.png""#));

        // 4. SQLite FTS5 320-email pagination + saved OAuth + deduplication + wipe
        let db_path = temp_root.join("test.sqlite");
        let vault = VaultDb::open(Some(&temp_root), Some(&db_path)).unwrap();
        vault
            .upsert_account(UpsertAccountInput {
                id: Some("acc-1".to_string()),
                provider: "hostinger".to_string(),
                email: "test@example.com".to_string(),
                display_name: "Test".to_string(),
                custom_label: "Hostinger".to_string(),
                color: "#a855f7".to_string(),
                auth_mode: "password".to_string(),
                imap_host: "imap.hostinger.com".to_string(),
                imap_port: 993,
                imap_secure: true,
                smtp_host: "smtp.hostinger.com".to_string(),
                smtp_port: 465,
                smtp_secure: true,
                credentials: serde_json::json!({"password": "secret"}),
                signature: String::new(),
                status: "connected".to_string(),
                last_error: None,
                last_synced_at: None,
                is_demo: false,
            })
            .unwrap();

        let now = chrono::Utc::now().timestamp_millis();
        let mut batch = Vec::with_capacity(320);
        for i in 0..320 {
            batch.push(MessageInput {
                id: Some(format!("msg-{i}")),
                remote_uid: 0,
                remote_path: "INBOX".to_string(),
                folder: "inbox".to_string(),
                thread_key: None,
                rfc_message_id: None,
                in_reply_to: None,
                references_list: Vec::new(),
                from_name: if i == 275 { "Target Sender".to_string() } else { format!("User {i}") },
                from_email: if i == 275 { "target@example.com".to_string() } else { format!("u{i}@example.com") },
                to: vec!["test@example.com".to_string()],
                cc: Vec::new(),
                subject: if i == 275 { "Quarterly Quantum Settlement".to_string() } else { format!("Update #{i}") },
                snippet: format!("Snippet {i}"),
                body_text: if i == 275 { "Special token needle_fts_991 inside body".to_string() } else { format!("Body {i}") },
                body_html_sanitized: format!("<p>Body {i}</p>"),
                has_remote_images: false,
                is_unread: i % 2 == 0,
                is_starred: false,
                snoozed_until: None,
                internal_date: now - 1_000_000 + (i as i64) * 1000,
                size_bytes: 0,
                is_demo: false,
                attachments: Vec::new(),
            });
        }
        vault.upsert_messages_batch("acc-1", batch).unwrap();

        let t0 = Instant::now();
        let fts = vault
            .query_messages(&QueryMessagesParams {
                view_mode: Some("unified".to_string()),
                q: Some("needle_fts_991".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(fts.items.len(), 1);
        assert_eq!(fts.items[0].id, "msg-275");
        assert!(t0.elapsed().as_millis() < 50);

        vault.save_oauth_client("google", "123-abc.apps.googleusercontent.com", Some("sec-1")).unwrap();
        let (cid, csec) = vault.get_oauth_client("google").unwrap();
        assert_eq!(cid, "123-abc.apps.googleusercontent.com");
        assert_eq!(csec.as_deref(), Some("sec-1"));

        // 5. Unified Calendar encrypted storage + ICS parser + cascade wipe
        let sample_ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:evt-test-1\r\nSUMMARY:Weekly Architecture Review\r\nDESCRIPTION:Private agenda notes\r\nLOCATION:Google Meet\r\nDTSTART:20261208T100000Z\r\nDTEND:20261208T110000Z\r\nATTENDEE:mailto:founder@example.com\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let ics_parsed = parse_ics_events(sample_ics, "");
        assert_eq!(ics_parsed.len(), 1);
        assert_eq!(ics_parsed[0].title, "Weekly Architecture Review");
        let saved_ev = vault.upsert_calendar_event("acc-1", &ics_parsed[0]).unwrap();
        assert_eq!(saved_ev.description, "Private agenda notes");
        let queried_evs = vault
            .query_calendar_events(ics_parsed[0].start_ms - 60_000, ics_parsed[0].end_ms + 60_000, None)
            .unwrap();
        assert_eq!(queried_evs.len(), 1);

        vault.delete_account_completely("acc-1").unwrap();
        assert_eq!(vault.list_accounts().len(), 0);
        assert_eq!(
            vault
                .query_calendar_events(ics_parsed[0].start_ms - 60_000, ics_parsed[0].end_ms + 60_000, None)
                .unwrap()
                .len(),
            0
        );
        drop(vault);

        let _ = fs::remove_dir_all(&temp_root);
    }
}
