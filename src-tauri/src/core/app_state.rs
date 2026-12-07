use crate::accounts::account_manager::AccountManager;
use crate::auth::token_manager::TokenManager;
use crate::core::configuration::AppConfiguration;
use crate::gmail::client::{build_shared_http_client, GmailClient};
use crate::settings::AppSettings;
use crate::sync::scheduler::SyncScheduler;
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::{Mutex, Notify, RwLock};

pub struct AppState {
    pub config: AppConfiguration,
    pub accounts: Arc<AccountManager>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub sync_scheduler: Arc<SyncScheduler>,
    pub db_pool: Option<SqlitePool>,
    pub gmail_client: GmailClient,
    pub token_manager: TokenManager,
    pub sync_wake: Arc<Notify>,
    pub active_account_id: Arc<RwLock<Option<String>>>,
    pub window_focused: Arc<AtomicBool>,
    pub shutdown_flag: Arc<AtomicBool>,
    pub notified_email_ids: Arc<Mutex<HashSet<String>>>,
}

impl AppState {
    pub fn new(
        config: AppConfiguration,
        db_pool: Option<SqlitePool>,
        initial_settings: AppSettings,
    ) -> Self {
        let max_concurrency = initial_settings.max_sync_concurrency;
        let shared_http = build_shared_http_client();
        Self {
            config,
            accounts: Arc::new(AccountManager::new()),
            settings: Arc::new(RwLock::new(initial_settings)),
            sync_scheduler: Arc::new(SyncScheduler::new(max_concurrency)),
            db_pool,
            gmail_client: GmailClient::with_client(shared_http.clone()),
            token_manager: TokenManager::with_client(shared_http),
            sync_wake: Arc::new(Notify::new()),
            active_account_id: Arc::new(RwLock::new(None)),
            window_focused: Arc::new(AtomicBool::new(true)),
            shutdown_flag: Arc::new(AtomicBool::new(false)),
            notified_email_ids: Arc::new(Mutex::new(HashSet::new())),
        }
    }
}
