pub mod accounts;
pub mod auth;
pub mod core;
pub mod database;
pub mod gmail;
pub mod notifications;
pub mod search;
pub mod security;
pub mod settings;
pub mod sync;

use crate::accounts::account_state::{AccountConnectionStatus, AccountSummary};
use crate::auth::credential_store::CredentialStore;
use crate::auth::oauth::GoogleOAuthFlow;
use crate::core::app_state::AppState;
use crate::core::configuration::{AppConfiguration, OAuthClientConfig, OAuthStatusDto};
use crate::core::errors::{AppError, AppResult};
use crate::core::events::{
    NewMailEvent, SyncDeltaEvent, SyncProgressEvent, EVENT_ACCOUNT_UPDATED, EVENT_NEW_MAIL,
    EVENT_SYNC_DELTA, EVENT_SYNC_PROGRESS,
};
use crate::database::connection::open_encrypted_pool;
use crate::database::models::{
    AccountSyncDiagnosticsDto, ContactDto, EmailBodyDto, EmailDto, LabelDto,
};
use crate::database::repositories::{
    AccountRepository, ContactRepository, EmailRepository, LabelRepository, SyncStateRepository,
};
use crate::gmail::attachments::{
    download_attachment as gmail_download_attachment, DownloadedAttachmentResult,
};
use crate::gmail::drafts::{
    create_draft, delete_draft as gmail_delete_draft, update_draft, GmailDraftResponse,
};
use crate::gmail::messages::{
    batch_modify_messages, delete_message_permanently as gmail_delete_permanently, modify_message,
    parse_gmail_message, trash_message, untrash_message,
};
use crate::gmail::profile::fetch_profile;
use crate::gmail::sending::{send_message, OutgoingEmailRequest, SentMessageResponse};
use crate::security::encryption::get_or_create_database_key;
use crate::settings::AppSettings;
use crate::sync::scheduler::{compute_poll_interval_secs, with_jitter};
use crate::sync::workers::{sync_account_shared, SyncReport};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager, RunEvent, State};
use tauri_plugin_opener::OpenerExt;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const TAB_PALETTE: &[&str] = &[
    "#4c8bf5", "#10b981", "#f59e0b", "#a855f7", "#ec4899", "#06b6d4", "#ef4444", "#84cc16",
];

async fn get_token_for_account(
    state: &AppState,
    account_id: &str,
    cfg: &OAuthClientConfig,
) -> AppResult<String> {
    state
        .token_manager
        .get_valid_access_token(account_id, cfg)
        .await
}

#[tauri::command]
async fn get_oauth_status(state: State<'_, AppState>) -> AppResult<OAuthStatusDto> {
    Ok(state.config.oauth_status())
}

#[tauri::command]
async fn list_accounts(state: State<'_, AppState>) -> AppResult<Vec<AccountSummary>> {
    Ok(state.accounts.list().await)
}

#[tauri::command]
async fn list_emails(
    state: State<'_, AppState>,
    account_id: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<EmailDto>> {
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    EmailRepository::list_emails(pool, account_id.as_deref(), limit.unwrap_or(200)).await
}

#[tauri::command]
async fn get_email_body(
    state: State<'_, AppState>,
    email_id: String,
) -> AppResult<Option<EmailBodyDto>> {
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    EmailRepository::get_email_body(pool, &email_id).await
}

#[tauri::command]
async fn list_labels(
    state: State<'_, AppState>,
    account_id: Option<String>,
) -> AppResult<Vec<LabelDto>> {
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    LabelRepository::list_user_labels(pool, account_id.as_deref()).await
}

#[tauri::command]
async fn list_contacts(
    state: State<'_, AppState>,
    query: Option<String>,
    limit: Option<i64>,
) -> AppResult<Vec<ContactDto>> {
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    ContactRepository::list_contacts(pool, query.as_deref().unwrap_or(""), limit.unwrap_or(20))
        .await
}

#[tauri::command]
async fn set_active_sync_context(
    state: State<'_, AppState>,
    active_account_id: Option<String>,
    window_focused: bool,
) -> AppResult<()> {
    state
        .window_focused
        .store(window_focused, Ordering::Relaxed);
    {
        let mut guard = state.active_account_id.write().await;
        *guard = active_account_id;
    }
    state.sync_wake.notify_one();
    Ok(())
}

#[tauri::command]
async fn list_sync_diagnostics(
    state: State<'_, AppState>,
) -> AppResult<Vec<AccountSyncDiagnosticsDto>> {
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    SyncStateRepository::list_all_diagnostics(pool).await
}

#[tauri::command]
async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
async fn update_settings(
    state: State<'_, AppState>,
    new_settings: AppSettings,
) -> AppResult<AppSettings> {
    if new_settings.default_sync_interval_secs < 5 {
        return Err(AppError::Validation(
            "Sync interval must be at least 5 seconds to respect Gmail API quotas".into(),
        ));
    }
    {
        let mut guard = state.settings.write().await;
        *guard = new_settings.clone();
    }
    state.sync_wake.notify_one();
    Ok(new_settings)
}

#[tauri::command]
async fn rename_account(
    state: State<'_, AppState>,
    account_id: String,
    custom_label: String,
    color: String,
) -> AppResult<AccountSummary> {
    if custom_label.trim().is_empty() {
        return Err(AppError::Validation("Account label cannot be empty".into()));
    }
    let updated = state
        .accounts
        .rename(&account_id, custom_label.trim().to_string(), color)
        .await?;
    if let Some(pool) = &state.db_pool {
        AccountRepository::upsert_account(pool, &updated).await?;
    }
    Ok(updated)
}

#[tauri::command]
async fn send_email(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    request: OutgoingEmailRequest,
) -> AppResult<SentMessageResponse> {
    if request.to.is_empty() {
        return Err(AppError::Validation(
            "At least one recipient is required".into(),
        ));
    }
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let token = get_token_for_account(&state, &request.account_id, cfg).await?;
    let sent = send_message(&state.gmail_client, &token, &request).await?;

    if let Some(pool) = &state.db_pool {
        let _ = sync_account_shared(
            pool,
            &state.accounts,
            &state.sync_scheduler,
            cfg,
            &state.token_manager,
            &state.gmail_client,
            &request.account_id,
        )
        .await;
        if let Some(updated) = state
            .accounts
            .list()
            .await
            .into_iter()
            .find(|a| a.id == request.account_id)
        {
            let _ = app.emit(EVENT_ACCOUNT_UPDATED, &updated);
        }
    }

    Ok(sent)
}

#[tauri::command]
async fn save_draft(
    state: State<'_, AppState>,
    request: OutgoingEmailRequest,
    gmail_draft_id: Option<String>,
) -> AppResult<GmailDraftResponse> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let token = get_token_for_account(&state, &request.account_id, cfg).await?;
    match gmail_draft_id {
        Some(id) if !id.is_empty() => {
            update_draft(&state.gmail_client, &token, &id, &request).await
        }
        _ => create_draft(&state.gmail_client, &token, &request).await,
    }
}

#[tauri::command]
async fn delete_draft(
    state: State<'_, AppState>,
    account_id: String,
    gmail_draft_id: String,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    gmail_delete_draft(&state.gmail_client, &token, &gmail_draft_id).await
}

#[tauri::command]
async fn modify_email_labels(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_id: String,
    add_labels: Vec<String>,
    remove_labels: Vec<String>,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    let updated = modify_message(
        &state.gmail_client,
        &token,
        &gmail_message_id,
        add_labels,
        remove_labels,
    )
    .await?;
    let parsed = parse_gmail_message(updated);
    EmailRepository::upsert_synced_email(pool, &account_id, &parsed).await
}

#[tauri::command]
async fn batch_modify_emails(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_ids: Vec<String>,
    add_labels: Vec<String>,
    remove_labels: Vec<String>,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    batch_modify_messages(
        &state.gmail_client,
        &token,
        gmail_message_ids,
        add_labels,
        remove_labels,
    )
    .await?;
    let _ = sync_account_shared(
        pool,
        &state.accounts,
        &state.sync_scheduler,
        cfg,
        &state.token_manager,
        &state.gmail_client,
        &account_id,
    )
    .await;
    Ok(())
}

#[tauri::command]
async fn trash_email(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_id: String,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    let updated = trash_message(&state.gmail_client, &token, &gmail_message_id).await?;
    let parsed = parse_gmail_message(updated);
    EmailRepository::upsert_synced_email(pool, &account_id, &parsed).await
}

#[tauri::command]
async fn untrash_email(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_id: String,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    let updated = untrash_message(&state.gmail_client, &token, &gmail_message_id).await?;
    let parsed = parse_gmail_message(updated);
    EmailRepository::upsert_synced_email(pool, &account_id, &parsed).await
}

#[tauri::command]
async fn delete_email_permanently(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_id: String,
) -> AppResult<()> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    gmail_delete_permanently(&state.gmail_client, &token, &gmail_message_id).await?;
    EmailRepository::delete_email_local(pool, &account_id, &gmail_message_id).await
}

#[tauri::command]
async fn download_attachment(
    state: State<'_, AppState>,
    account_id: String,
    gmail_message_id: String,
    gmail_attachment_id: String,
    local_attachment_id: String,
) -> AppResult<DownloadedAttachmentResult> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let token = get_token_for_account(&state, &account_id, cfg).await?;
    gmail_download_attachment(
        &state.gmail_client,
        &token,
        &state.config.attachments_dir,
        &account_id,
        &gmail_message_id,
        &gmail_attachment_id,
        &local_attachment_id,
    )
    .await
}

#[tauri::command]
async fn sync_account_now(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    account_id: String,
) -> AppResult<SyncReport> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;

    let _ = app.emit(
        EVENT_SYNC_PROGRESS,
        SyncProgressEvent {
            account_id: account_id.clone(),
            status: "syncing".into(),
            synced_messages: 0,
            message: None,
        },
    );

    let report = sync_account_shared(
        pool,
        &state.accounts,
        &state.sync_scheduler,
        cfg,
        &state.token_manager,
        &state.gmail_client,
        &account_id,
    )
    .await;

    if let Some(updated_acc) = state
        .accounts
        .list()
        .await
        .into_iter()
        .find(|a| a.id == account_id)
    {
        let _ = app.emit(EVENT_ACCOUNT_UPDATED, &updated_acc);
        if let Ok(r) = &report {
            if !r.upserted_emails.is_empty() || !r.deleted_email_ids.is_empty() {
                let _ = app.emit(
                    EVENT_SYNC_DELTA,
                    SyncDeltaEvent {
                        account_id: updated_acc.id.clone(),
                        upserted_emails: r.upserted_emails.clone(),
                        deleted_email_ids: r.deleted_email_ids.clone(),
                        unread_count: r.unread_count,
                    },
                );
            }
            for nm in &r.new_mail {
                let _ = app.emit(
                    EVENT_NEW_MAIL,
                    NewMailEvent {
                        account_id: updated_acc.id.clone(),
                        account_label: updated_acc.custom_label_or_email(),
                        email_id: nm.email_id.clone(),
                        from_name: nm.from_name.clone(),
                        subject: nm.subject.clone(),
                    },
                );
            }
        }
    }

    match &report {
        Ok(r) => {
            let _ = app.emit(
                EVENT_SYNC_PROGRESS,
                SyncProgressEvent {
                    account_id,
                    status: "connected".into(),
                    synced_messages: r.synced_messages,
                    message: None,
                },
            );
        }
        Err(e) => {
            let _ = app.emit(
                EVENT_SYNC_PROGRESS,
                SyncProgressEvent {
                    account_id,
                    status: e.code().to_string(),
                    synced_messages: 0,
                    message: Some(e.to_string()),
                },
            );
        }
    }

    report
}

#[tauri::command]
async fn sync_all_accounts(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Vec<AccountSummary>> {
    let cfg =
        state.config.oauth_client.as_ref().ok_or_else(|| {
            AppError::InvalidCredentials("Google OAuth configuration missing".into())
        })?;
    let pool = state
        .db_pool
        .as_ref()
        .ok_or_else(|| AppError::Database("Database pool is not initialized".into()))?;

    let accounts = state.accounts.list().await;
    let mut handles = Vec::with_capacity(accounts.len());

    for acc in accounts {
        let pool_c = pool.clone();
        let mgr_c = state.accounts.clone();
        let sched_c = state.sync_scheduler.clone();
        let cfg_c = cfg.clone();
        let tm_c = state.token_manager.clone();
        let gc_c = state.gmail_client.clone();
        let app_c = app.clone();
        let acc_id = acc.id.clone();

        handles.push(tokio::spawn(async move {
            let res =
                sync_account_shared(&pool_c, &mgr_c, &sched_c, &cfg_c, &tm_c, &gc_c, &acc_id).await;
            if let Some(updated) = mgr_c.list().await.into_iter().find(|a| a.id == acc_id) {
                let _ = app_c.emit(EVENT_ACCOUNT_UPDATED, &updated);
                if let Ok(r) = res {
                    if !r.upserted_emails.is_empty() || !r.deleted_email_ids.is_empty() {
                        let _ = app_c.emit(
                            EVENT_SYNC_DELTA,
                            SyncDeltaEvent {
                                account_id: updated.id.clone(),
                                upserted_emails: r.upserted_emails,
                                deleted_email_ids: r.deleted_email_ids,
                                unread_count: r.unread_count,
                            },
                        );
                    }
                    for nm in r.new_mail {
                        let _ = app_c.emit(
                            EVENT_NEW_MAIL,
                            NewMailEvent {
                                account_id: updated.id.clone(),
                                account_label: updated.custom_label_or_email(),
                                email_id: nm.email_id,
                                from_name: nm.from_name,
                                subject: nm.subject,
                            },
                        );
                    }
                }
            }
        }));
    }

    for h in handles {
        let _ = h.await;
    }

    Ok(state.accounts.list().await)
}

#[tauri::command]
async fn start_google_oauth(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<AccountSummary> {
    let cfg = state.config.oauth_client.as_ref().ok_or_else(|| {
        AppError::InvalidCredentials(
            "Google OAuth configuration not found. Place credentials/google-oauth.json and restart."
                .into(),
        )
    })?;

    let temp_id = format!("pending-{}", Uuid::new_v4());
    let app_handle = app.clone();

    let tokens = GoogleOAuthFlow::authenticate_new_account(cfg, &temp_id, move |auth_url| {
        app_handle
            .opener()
            .open_url(auth_url, None::<&str>)
            .map_err(|e| AppError::Authentication(format!("Failed to open system browser: {e}")))
    })
    .await?;

    let profile = match fetch_profile(&state.gmail_client, &tokens.access_token).await {
        Ok(p) => p,
        Err(err) => {
            let _ = CredentialStore::delete_tokens(&temp_id);
            return Err(err);
        }
    };

    // Always preserve existing account ID and cached emails on reconnection
    let existing_mem = state.accounts.find_by_email(&profile.email_address).await;
    let existing_db = if existing_mem.is_none() {
        if let Some(pool) = &state.db_pool {
            AccountRepository::find_by_email(pool, &profile.email_address)
                .await
                .ok()
                .flatten()
        } else {
            None
        }
    } else {
        None
    };

    let existing = existing_mem.or(existing_db);
    let existing_list = state.accounts.list().await;
    let now_iso = Utc::now().to_rfc3339();

    let mut account = if let Some(mut prev) = existing {
        prev.status = AccountConnectionStatus::Connected;
        prev.last_error = None;
        prev.last_synced_at = Some(now_iso);
        prev
    } else {
        let id = Uuid::new_v4().to_string();
        let tab_order = existing_list.len() as i32;
        let color = TAB_PALETTE[existing_list.len() % TAB_PALETTE.len()].to_string();
        let local_part = profile
            .email_address
            .split('@')
            .next()
            .unwrap_or("Gmail")
            .to_string();

        AccountSummary {
            id,
            email: profile.email_address.clone(),
            display_name: local_part,
            custom_label: profile.email_address.clone(),
            color,
            avatar_url: None,
            tab_order,
            status: AccountConnectionStatus::Connected,
            unread_count: 0,
            last_error: None,
            sync_interval_secs: 10,
            last_synced_at: Some(now_iso),
        }
    };

    // Store refreshed tokens securely in Windows Credential Manager under final account_id
    CredentialStore::save_tokens(&account.id, &tokens)?;
    let _ = CredentialStore::delete_tokens(&temp_id);

    if let Some(pool) = &state.db_pool {
        AccountRepository::upsert_account(pool, &account).await?;
    }
    state.accounts.upsert(account.clone()).await;

    // Immediately trigger Gmail synchronization for the connected/reconnected account
    if let Some(pool) = &state.db_pool {
        if let Ok(report) = sync_account_shared(
            pool,
            &state.accounts,
            &state.sync_scheduler,
            cfg,
            &state.token_manager,
            &state.gmail_client,
            &account.id,
        )
        .await
        {
            account.unread_count = report.unread_count;
            account.status = AccountConnectionStatus::Connected;
            account.last_error = None;
        }
    }

    state.sync_wake.notify_one();
    let _ = app.emit(EVENT_ACCOUNT_UPDATED, &account);
    Ok(account)
}

trait AccountLabelHelper {
    fn custom_label_or_email(&self) -> String;
}

impl AccountLabelHelper for AccountSummary {
    fn custom_label_or_email(&self) -> String {
        if self.custom_label.trim().is_empty() {
            self.email.clone()
        } else {
            self.custom_label.clone()
        }
    }
}

pub fn run() {
    let default_log = if cfg!(debug_assertions) {
        "universalmail=info"
    } else {
        "universalmail=warn"
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_log)),
        )
        .init();

    let config =
        AppConfiguration::load().expect("Failed to initialize UniversalMail configuration");

    let (db_pool, initial_accounts) = tauri::async_runtime::block_on(async {
        let key = get_or_create_database_key()
            .expect("Failed to initialize Windows Credential Manager database key");
        let pool = open_encrypted_pool(&config.database_path, &key)
            .await
            .expect("Failed to open SQLCipher encrypted database");
        let accounts = AccountRepository::list_accounts(&pool)
            .await
            .unwrap_or_default();
        (Some(pool), accounts)
    });

    let state = AppState::new(config, db_pool);
    tauri::async_runtime::block_on(async {
        for acc in initial_accounts {
            state.accounts.upsert(acc).await;
        }
    });

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut next_due: HashMap<String, tokio::time::Instant> = HashMap::new();
                loop {
                    let st = handle.state::<AppState>();
                    if st.shutdown_flag.load(Ordering::Relaxed) {
                        break;
                    }

                    let wake = st.sync_wake.clone();
                    let settings = st.settings.read().await.clone();
                    let window_focused = st.window_focused.load(Ordering::Relaxed);

                    let mut next_sleep = std::time::Duration::from_secs(60);

                    if window_focused || settings.background_sync_enabled {
                        if let (Some(cfg), Some(pool)) =
                            (st.config.oauth_client.clone(), st.db_pool.clone())
                        {
                            let active_id = st.active_account_id.read().await.clone();
                            let accounts = st.accounts.list().await;
                            let diagnostics = SyncStateRepository::list_all_diagnostics(&pool)
                                .await
                                .unwrap_or_default();
                            let retry_by_account: HashMap<String, Option<i64>> = diagnostics
                                .into_iter()
                                .map(|d| (d.account_id, d.next_retry_at))
                                .collect();
                            let now = tokio::time::Instant::now();
                            let now_epoch = Utc::now().timestamp();
                            let mut earliest_due: Option<tokio::time::Instant> = None;

                            for acc in accounts {
                                if acc.status == AccountConnectionStatus::Paused
                                    || acc.status == AccountConnectionStatus::NeedsReconnect
                                {
                                    continue;
                                }
                                if (acc.status == AccountConnectionStatus::Offline
                                    || acc.status == AccountConnectionStatus::Error)
                                    && !settings.auto_retry_enabled
                                {
                                    continue;
                                }

                                if let Some(Some(retry_at)) = retry_by_account.get(&acc.id) {
                                    if now_epoch < *retry_at {
                                        let retry_wait = (*retry_at - now_epoch) as u64;
                                        let retry_instant =
                                            now + std::time::Duration::from_secs(retry_wait);
                                        earliest_due = Some(
                                            earliest_due
                                                .map_or(retry_instant, |e| e.min(retry_instant)),
                                        );
                                        continue;
                                    }
                                }

                                let due = next_due.get(&acc.id).copied().unwrap_or(now);
                                if now < due {
                                    earliest_due = Some(earliest_due.map_or(due, |e| e.min(due)));
                                    continue;
                                }

                                let is_active = active_id.as_deref() == Some(acc.id.as_str());
                                let base_secs = compute_poll_interval_secs(
                                    &settings.sync_profile,
                                    settings.default_sync_interval_secs,
                                    is_active,
                                    window_focused,
                                );
                                let jittered = with_jitter(base_secs);
                                let next_instant = now + std::time::Duration::from_secs(jittered);
                                next_due.insert(acc.id.clone(), next_instant);
                                earliest_due = Some(
                                    earliest_due.map_or(next_instant, |e| e.min(next_instant)),
                                );

                                let pool_c = pool.clone();
                                let mgr_c = st.accounts.clone();
                                let sched_c = st.sync_scheduler.clone();
                                let cfg_c = cfg.clone();
                                let tm_c = st.token_manager.clone();
                                let gc_c = st.gmail_client.clone();
                                let app_c = handle.clone();
                                let acc_id = acc.id.clone();

                                tokio::spawn(async move {
                                    let res = sync_account_shared(
                                        &pool_c, &mgr_c, &sched_c, &cfg_c, &tm_c, &gc_c, &acc_id,
                                    )
                                    .await;
                                    if let Some(updated) =
                                        mgr_c.list().await.into_iter().find(|a| a.id == acc_id)
                                    {
                                        let _ = app_c.emit(EVENT_ACCOUNT_UPDATED, &updated);
                                        if let Ok(r) = res {
                                            if !r.upserted_emails.is_empty()
                                                || !r.deleted_email_ids.is_empty()
                                            {
                                                let _ = app_c.emit(
                                                    EVENT_SYNC_DELTA,
                                                    SyncDeltaEvent {
                                                        account_id: updated.id.clone(),
                                                        upserted_emails: r.upserted_emails,
                                                        deleted_email_ids: r.deleted_email_ids,
                                                        unread_count: r.unread_count,
                                                    },
                                                );
                                            }
                                            for nm in r.new_mail {
                                                let _ = app_c.emit(
                                                    EVENT_NEW_MAIL,
                                                    NewMailEvent {
                                                        account_id: updated.id.clone(),
                                                        account_label: updated
                                                            .custom_label_or_email(),
                                                        email_id: nm.email_id,
                                                        from_name: nm.from_name,
                                                        subject: nm.subject,
                                                    },
                                                );
                                            }
                                        }
                                    }
                                });
                            }

                            if let Some(target) = earliest_due {
                                let delta = target.saturating_duration_since(now);
                                next_sleep = delta
                                    .max(std::time::Duration::from_secs(1))
                                    .min(std::time::Duration::from_secs(60));
                            }
                        }
                    }

                    tokio::select! {
                        _ = tokio::time::sleep(next_sleep) => {},
                        _ = wake.notified() => {},
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_oauth_status,
            list_accounts,
            list_emails,
            get_email_body,
            list_labels,
            list_contacts,
            list_sync_diagnostics,
            set_active_sync_context,
            get_settings,
            update_settings,
            rename_account,
            send_email,
            save_draft,
            delete_draft,
            modify_email_labels,
            batch_modify_emails,
            trash_email,
            untrash_email,
            delete_email_permanently,
            download_attachment,
            sync_account_now,
            sync_all_accounts,
            start_google_oauth,
        ])
        .build(tauri::generate_context!())
        .expect("error while building UniversalMail");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            let st = app_handle.state::<AppState>();
            st.shutdown_flag.store(true, Ordering::Relaxed);
            st.sync_wake.notify_waiters();
        }
    });
}
