use crate::accounts::account_manager::AccountManager;
use crate::accounts::account_state::AccountConnectionStatus;
use crate::auth::token_manager::{TokenManager, TokenStore, WindowsCredentialStore};
use crate::core::configuration::OAuthClientConfig;
use crate::core::errors::{AppError, AppResult};
use crate::database::models::{EmailDto, SyncStateRecord};
use crate::database::repositories::{
    AccountRepository, EmailRepository, LabelRepository, SyncStateRepository,
};
use crate::gmail::client::GmailClient;
use crate::gmail::labels::list_labels;
use crate::gmail::messages::{
    collect_history_delta, get_message, list_history, list_messages, parse_gmail_message,
    HistoryRecord,
};
use crate::gmail::profile::fetch_profile;
use crate::sync::retry::compute_backoff;
use crate::sync::scheduler::SyncScheduler;
use chrono::Utc;
use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct NewMailSummary {
    pub email_id: String,
    pub from_name: String,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SyncMetrics {
    pub detect_ms: u64,
    pub fetch_ms: u64,
    pub save_ms: u64,
    pub api_calls: u32,
    pub retries: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncReport {
    pub account_id: String,
    pub synced_messages: u32,
    pub unread_count: u32,
    pub total_messages: u32,
    pub used_history_api: bool,
    pub new_mail: Vec<NewMailSummary>,
    pub upserted_emails: Vec<EmailDto>,
    pub deleted_email_ids: Vec<String>,
    pub metrics: SyncMetrics,
}

fn is_transient_error(err: &AppError) -> bool {
    match err {
        AppError::NetworkError(_) | AppError::RateLimited { .. } => true,
        AppError::GmailApi { status, .. } => *status == 429 || *status >= 500,
        _ => false,
    }
}

/// Executes a Gmail API call with automatic access-token refresh on 401 and
/// bounded exponential backoff + `Retry-After` honoring for transient 429/5xx/network errors.
async fn execute_with_auth_and_retry<T, F, Fut>(
    account_id: &str,
    oauth_cfg: &OAuthClientConfig,
    token_manager: &TokenManager,
    token_store: &dyn TokenStore,
    api_calls: &AtomicU32,
    retries: &AtomicU32,
    op: F,
) -> AppResult<T>
where
    F: Fn(String) -> Fut,
    Fut: Future<Output = AppResult<T>>,
{
    let mut attempt: u32 = 0;
    let mut refreshed_after_401 = false;

    loop {
        let access_token = if refreshed_after_401 {
            token_manager
                .force_refresh_with_store(account_id, oauth_cfg, token_store)
                .await?
        } else {
            token_manager
                .get_valid_access_token_with_store(account_id, oauth_cfg, token_store)
                .await?
        };

        api_calls.fetch_add(1, Ordering::Relaxed);
        match op(access_token).await {
            Ok(val) => return Ok(val),
            Err(AppError::AuthExpired(_)) if !refreshed_after_401 => {
                refreshed_after_401 = true;
                retries.fetch_add(1, Ordering::Relaxed);
                continue;
            }
            Err(err) if is_transient_error(&err) && attempt < 2 => {
                attempt += 1;
                retries.fetch_add(1, Ordering::Relaxed);
                let delay = match &err {
                    AppError::RateLimited {
                        retry_after_secs: Some(s),
                        ..
                    } => std::time::Duration::from_secs((*s).min(5)),
                    _ => compute_backoff(attempt).min(std::time::Duration::from_secs(3)),
                };
                tokio::time::sleep(delay).await;
                continue;
            }
            Err(err) => return Err(err),
        }
    }
}

pub async fn sync_account(
    pool: &SqlitePool,
    account_manager: &AccountManager,
    scheduler: &SyncScheduler,
    oauth_cfg: &OAuthClientConfig,
    account_id: &str,
) -> AppResult<SyncReport> {
    let token_manager = TokenManager::new();
    let gmail_client = GmailClient::new();
    sync_account_shared(
        pool,
        account_manager,
        scheduler,
        oauth_cfg,
        &token_manager,
        &gmail_client,
        account_id,
    )
    .await
}

pub async fn sync_account_shared(
    pool: &SqlitePool,
    account_manager: &AccountManager,
    scheduler: &SyncScheduler,
    oauth_cfg: &OAuthClientConfig,
    token_manager: &TokenManager,
    gmail_client: &GmailClient,
    account_id: &str,
) -> AppResult<SyncReport> {
    sync_account_with_deps(
        pool,
        account_manager,
        scheduler,
        oauth_cfg,
        token_manager,
        &WindowsCredentialStore,
        gmail_client,
        account_id,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn sync_account_with_deps(
    pool: &SqlitePool,
    account_manager: &AccountManager,
    scheduler: &SyncScheduler,
    oauth_cfg: &OAuthClientConfig,
    token_manager: &TokenManager,
    token_store: &dyn TokenStore,
    gmail_client: &GmailClient,
    account_id: &str,
) -> AppResult<SyncReport> {
    let Some(_guard) = scheduler.try_begin_account_sync(account_id).await? else {
        let (unread, total) = EmailRepository::count_unread_inbox(pool, account_id).await?;
        return Ok(SyncReport {
            account_id: account_id.to_string(),
            synced_messages: 0,
            unread_count: unread,
            total_messages: total,
            used_history_api: false,
            new_mail: Vec::new(),
            upserted_emails: Vec::new(),
            deleted_email_ids: Vec::new(),
            metrics: SyncMetrics::default(),
        });
    };

    let mut sync_state = SyncStateRepository::get(pool, account_id)
        .await?
        .unwrap_or_else(|| SyncStateRecord {
            account_id: account_id.to_string(),
            ..Default::default()
        });

    if sync_state.is_paused {
        let (unread, total) = EmailRepository::count_unread_inbox(pool, account_id).await?;
        return Ok(SyncReport {
            account_id: account_id.to_string(),
            synced_messages: 0,
            unread_count: unread,
            total_messages: total,
            used_history_api: false,
            new_mail: Vec::new(),
            upserted_emails: Vec::new(),
            deleted_email_ids: Vec::new(),
            metrics: SyncMetrics::default(),
        });
    }

    let started_at = Utc::now().to_rfc3339();
    sync_state.last_sync_started_at = Some(started_at);
    let _ = SyncStateRepository::upsert(pool, &sync_state).await;
    let _ = account_manager
        .set_status(account_id, AccountConnectionStatus::Syncing, None)
        .await;

    let result = run_sync_inner(
        pool,
        oauth_cfg,
        token_manager,
        token_store,
        gmail_client,
        account_id,
        &mut sync_state,
    )
    .await;

    let (unread_count, total_messages) = EmailRepository::count_unread_inbox(pool, account_id)
        .await
        .unwrap_or((0, 0));

    match result {
        Ok(outcome) => {
            sync_state.last_sync_completed_at = Some(Utc::now().to_rfc3339());
            sync_state.consecutive_failures = 0;
            sync_state.next_retry_at = None;
            SyncStateRepository::upsert(pool, &sync_state).await?;

            // Never delete cached emails; update status & counts cleanly.
            AccountRepository::update_status_and_counts(
                pool,
                account_id,
                AccountConnectionStatus::Connected,
                None,
                unread_count,
                total_messages,
            )
            .await?;

            if let Some(mut acc) = account_manager
                .list()
                .await
                .into_iter()
                .find(|a| a.id == account_id)
            {
                acc.status = AccountConnectionStatus::Connected;
                acc.last_error = None;
                acc.unread_count = unread_count;
                acc.last_synced_at = sync_state.last_sync_completed_at.clone();
                account_manager.upsert(acc).await;
            }

            tracing::info!(
                account_id = %account_id,
                used_history_api = outcome.used_history_api,
                synced = outcome.synced_messages,
                deleted = outcome.deleted_email_ids.len(),
                detect_ms = outcome.metrics.detect_ms,
                fetch_ms = outcome.metrics.fetch_ms,
                save_ms = outcome.metrics.save_ms,
                api_calls = outcome.metrics.api_calls,
                retries = outcome.metrics.retries,
                "Gmail sync completed"
            );

            Ok(SyncReport {
                account_id: account_id.to_string(),
                synced_messages: outcome.synced_messages,
                unread_count,
                total_messages,
                used_history_api: outcome.used_history_api,
                new_mail: outcome.new_mail,
                upserted_emails: outcome.upserted_emails,
                deleted_email_ids: outcome.deleted_email_ids,
                metrics: outcome.metrics,
            })
        }
        Err(err) => {
            sync_state.consecutive_failures += 1;
            let backoff_secs = match &err {
                AppError::RateLimited {
                    retry_after_secs: Some(s),
                    ..
                } => *s as i64,
                _ => compute_backoff(sync_state.consecutive_failures as u32).as_secs() as i64,
            };
            sync_state.next_retry_at = Some(Utc::now().timestamp() + backoff_secs);
            let _ = SyncStateRepository::upsert(pool, &sync_state).await;

            let (new_status, err_msg) = match &err {
                AppError::AuthExpired(msg) | AppError::InvalidCredentials(msg) => {
                    (AccountConnectionStatus::NeedsReconnect, msg.clone())
                }
                AppError::NetworkError(msg) => (AccountConnectionStatus::Offline, msg.clone()),
                _ => (AccountConnectionStatus::Error, err.to_string()),
            };

            tracing::warn!(
                account_id = %account_id,
                error_code = err.code(),
                failures = sync_state.consecutive_failures,
                "Gmail sync failed; cached messages preserved"
            );

            // Preserve all cached messages & local DB records on auth or network failure!
            let _ = AccountRepository::update_status_and_counts(
                pool,
                account_id,
                new_status.clone(),
                Some(&err_msg),
                unread_count,
                total_messages,
            )
            .await;

            let _ = account_manager
                .set_status(account_id, new_status, Some(err_msg))
                .await;

            Err(err)
        }
    }
}

struct SyncOutcome {
    synced_messages: u32,
    used_history_api: bool,
    new_mail: Vec<NewMailSummary>,
    upserted_emails: Vec<EmailDto>,
    deleted_email_ids: Vec<String>,
    metrics: SyncMetrics,
}

async fn run_sync_inner(
    pool: &SqlitePool,
    oauth_cfg: &OAuthClientConfig,
    token_manager: &TokenManager,
    token_store: &dyn TokenStore,
    gmail_client: &GmailClient,
    account_id: &str,
    sync_state: &mut SyncStateRecord,
) -> AppResult<SyncOutcome> {
    let api_calls = AtomicU32::new(0);
    let retries = AtomicU32::new(0);
    let detect_start = Instant::now();

    let mut message_ids_to_fetch: Vec<String> = Vec::new();
    let mut newly_added_set: HashSet<String> = HashSet::new();
    let mut deleted_gmail_ids: Vec<String> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut used_history_api = false;
    let mut history_expired = false;
    let mut newest_history_id: Option<String> = None;

    if let Some(start_hid) = sync_state.last_history_id.clone() {
        let mut page_token: Option<String> = None;
        let mut all_records: Vec<HistoryRecord> = Vec::new();

        loop {
            let pt = page_token.clone();
            let hid = start_hid.clone();
            let res = execute_with_auth_and_retry(
                account_id,
                oauth_cfg,
                token_manager,
                token_store,
                &api_calls,
                &retries,
                |tok| {
                    let c = gmail_client.clone();
                    let h = hid.clone();
                    let p = pt.clone();
                    async move { list_history(&c, &tok, &h, p.as_deref()).await }
                },
            )
            .await;

            match res {
                Ok(hist_resp) => {
                    used_history_api = true;
                    if hist_resp.history_id.is_some() {
                        newest_history_id = hist_resp.history_id;
                    }
                    all_records.extend(hist_resp.history);
                    match hist_resp.next_page_token {
                        Some(next) if !next.is_empty() => page_token = Some(next),
                        _ => break,
                    }
                }
                Err(AppError::GmailApi { status: 404, .. }) => {
                    // Gmail historyId expired; fall back cleanly to paginated full reconcile.
                    history_expired = true;
                    all_records.clear();
                    used_history_api = false;
                    break;
                }
                Err(e) => return Err(e),
            }
        }

        if history_expired {
            sync_state.last_history_id = None;
        } else if used_history_api {
            let delta = collect_history_delta(&all_records);
            for id in delta.added_ids {
                if seen_ids.insert(id.clone()) {
                    newly_added_set.insert(id.clone());
                    message_ids_to_fetch.push(id);
                }
            }
            for id in delta.label_changed_ids {
                if seen_ids.insert(id.clone()) {
                    message_ids_to_fetch.push(id);
                }
            }
            deleted_gmail_ids = delta.deleted_ids;
        }
    }

    if !used_history_api {
        if let Ok(labels) = execute_with_auth_and_retry(
            account_id,
            oauth_cfg,
            token_manager,
            token_store,
            &api_calls,
            &retries,
            |tok| {
                let c = gmail_client.clone();
                async move { list_labels(&c, &tok).await }
            },
        )
        .await
        {
            let _ = LabelRepository::upsert_labels(pool, account_id, &labels).await;
        }

        let mut page_token = sync_state.next_page_token.clone();
        let mut pages_fetched = 0u32;

        while pages_fetched < 3 && message_ids_to_fetch.len() < 50 {
            let pt = page_token.clone();
            let list_resp = execute_with_auth_and_retry(
                account_id,
                oauth_cfg,
                token_manager,
                token_store,
                &api_calls,
                &retries,
                |tok| {
                    let c = gmail_client.clone();
                    let p = pt.clone();
                    async move { list_messages(&c, &tok, p.as_deref(), 25).await }
                },
            )
            .await?;

            for m in list_resp.messages {
                if seen_ids.insert(m.id.clone()) {
                    message_ids_to_fetch.push(m.id);
                }
            }
            pages_fetched += 1;

            match list_resp.next_page_token {
                Some(next) if !next.is_empty() => page_token = Some(next),
                _ => {
                    page_token = None;
                    sync_state.initial_sync_complete = true;
                    break;
                }
            }
        }
        sync_state.next_page_token = page_token;

        // Avoid re-downloading messages already stored in local encrypted SQLite during initial/paginated sync
        if !history_expired && !message_ids_to_fetch.is_empty() {
            if let Ok(already_stored) =
                EmailRepository::existing_gmail_ids(pool, account_id, &message_ids_to_fetch).await
            {
                if !already_stored.is_empty() {
                    message_ids_to_fetch.retain(|id| !already_stored.contains(id));
                }
            }
        }
    }

    let detect_ms = detect_start.elapsed().as_millis() as u64;
    let fetch_start = Instant::now();
    let mut parsed_messages = Vec::with_capacity(message_ids_to_fetch.len());

    for msg_id in &message_ids_to_fetch {
        let id_clone = msg_id.clone();
        let full_msg = execute_with_auth_and_retry(
            account_id,
            oauth_cfg,
            token_manager,
            token_store,
            &api_calls,
            &retries,
            |tok| {
                let c = gmail_client.clone();
                let mid = id_clone.clone();
                async move { get_message(&c, &tok, &mid).await }
            },
        )
        .await?;

        parsed_messages.push(parse_gmail_message(full_msg));
    }
    let fetch_ms = fetch_start.elapsed().as_millis() as u64;

    let save_start = Instant::now();
    let mut deleted_email_ids = Vec::with_capacity(deleted_gmail_ids.len());
    for del_gid in &deleted_gmail_ids {
        EmailRepository::delete_email_local(pool, account_id, del_gid).await?;
        deleted_email_ids.push(format!("{account_id}:{del_gid}"));
    }

    let mut synced_count: u32 = 0;
    let mut new_mail: Vec<NewMailSummary> = Vec::new();
    let mut upserted_emails: Vec<EmailDto> = Vec::with_capacity(parsed_messages.len());

    for parsed in parsed_messages {
        let email_pk = format!("{account_id}:{}", parsed.gmail_message_id);
        if used_history_api
            && parsed.is_unread
            && newly_added_set.contains(&parsed.gmail_message_id)
        {
            new_mail.push(NewMailSummary {
                email_id: email_pk.clone(),
                from_name: parsed.from_name.clone(),
                subject: parsed.subject.clone(),
            });
        }
        EmailRepository::upsert_synced_email(pool, account_id, &parsed).await?;
        if let Some(dto) = EmailRepository::get_email_dto(pool, &email_pk).await? {
            upserted_emails.push(dto);
        }
        synced_count += 1;
    }
    let save_ms = save_start.elapsed().as_millis() as u64;

    if newest_history_id.is_none() {
        let profile = execute_with_auth_and_retry(
            account_id,
            oauth_cfg,
            token_manager,
            token_store,
            &api_calls,
            &retries,
            |tok| {
                let c = gmail_client.clone();
                async move { fetch_profile(&c, &tok).await }
            },
        )
        .await?;
        newest_history_id = Some(profile.history_id);
    }

    // Only advance historyId after all DB upserts and deletes succeed!
    if let Some(hid) = newest_history_id {
        sync_state.last_history_id = Some(hid);
    }

    Ok(SyncOutcome {
        synced_messages: synced_count,
        used_history_api,
        new_mail,
        upserted_emails,
        deleted_email_ids,
        metrics: SyncMetrics {
            detect_ms,
            fetch_ms,
            save_ms,
            api_calls: api_calls.load(Ordering::Relaxed),
            retries: retries.load(Ordering::Relaxed),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::account_state::AccountSummary;
    use crate::auth::credential_store::StoredOAuthTokens;
    use crate::auth::token_manager::tests::MemoryTokenStore;
    use crate::database::connection::open_encrypted_pool;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use chrono::Duration;
    use std::sync::{Arc, Mutex};
    use tempfile::tempdir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    const TEST_DB_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    async fn spawn_mock_google_server(
        token_status: &'static str,
        token_body: &'static str,
        revoked_gmail: Arc<Mutex<bool>>,
    ) -> (String, String) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let revoked_flag = *revoked_gmail.lock().unwrap();
                tokio::spawn(async move {
                    let mut buf = [0u8; 8192];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                    let (status, body) = if path == "/token" {
                        (token_status, token_body.to_string())
                    } else if revoked_flag {
                        (
                            "401 Unauthorized",
                            r#"{"error":{"code":401,"message":"Invalid Credentials"}}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/profile") {
                        (
                            "200 OK",
                            r#"{"emailAddress":"user@gmail.com","messagesTotal":10,"threadsTotal":5,"historyId":"200"}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/labels") {
                        ("200 OK", r#"{"labels":[]}"#.to_string())
                    } else if path.starts_with("/gmail/v1/users/me/messages?") {
                        (
                            "200 OK",
                            r#"{"messages":[{"id":"m1","threadId":"t1"}]}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/messages/m1") {
                        let encoded = URL_SAFE_NO_PAD.encode("Hello from synced Gmail inbox!");
                        (
                            "200 OK",
                            format!(
                                r#"{{"id":"m1","threadId":"t1","labelIds":["INBOX","UNREAD"],"snippet":"Hello from synced","internalDate":"1765000000000","payload":{{"headers":[{{"name":"From","value":"Alice <alice@example.com>"}},{{"name":"To","value":"user@gmail.com"}},{{"name":"Subject","value":"Live Inbox Sync"}}],"mimeType":"text/plain","body":{{"data":"{encoded}"}}}}}}"#
                            ),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/history") {
                        (
                            "200 OK",
                            r#"{"history":[{"id":"201","messagesAdded":[{"message":{"id":"m2","threadId":"t2"}}]}],"historyId":"205"}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/messages/m2") {
                        let encoded = URL_SAFE_NO_PAD.encode("Incremental History API message!");
                        (
                            "200 OK",
                            format!(
                                r#"{{"id":"m2","threadId":"t2","labelIds":["INBOX","UNREAD"],"snippet":"Incremental","internalDate":"1765000100000","payload":{{"headers":[{{"name":"From","value":"Bob <bob@example.com>"}},{{"name":"To","value":"user@gmail.com"}},{{"name":"Subject","value":"History Update"}}],"mimeType":"text/plain","body":{{"data":"{encoded}"}}}}}}"#
                            ),
                        )
                    } else {
                        ("404 Not Found", r#"{"error":"not found"}"#.to_string())
                    };

                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });

        (
            format!("http://127.0.0.1:{}/token", addr.port()),
            format!("http://127.0.0.1:{}/gmail/v1/users/me", addr.port()),
        )
    }

    #[tokio::test]
    async fn detects_revoked_authorization_and_preserves_cached_emails() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("revoked.db");
        let pool = open_encrypted_pool(&db_path, TEST_DB_KEY).await.unwrap();

        let revoked_flag = Arc::new(Mutex::new(false));
        let (token_uri, gmail_base) = spawn_mock_google_server(
            "400 Bad Request",
            r#"{"error":"invalid_grant","error_description":"Token has been revoked."}"#,
            revoked_flag.clone(),
        )
        .await;

        let oauth_cfg = OAuthClientConfig {
            client_id: "test-client".into(),
            client_secret: None,
            project_id: "test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".into(),
            token_uri,
            source_path: "test".into(),
        };

        let acc = AccountSummary {
            id: "acc-preserve".into(),
            email: "user@gmail.com".into(),
            display_name: "user".into(),
            custom_label: "Work".into(),
            color: "#4c8bf5".into(),
            avatar_url: None,
            tab_order: 0,
            status: AccountConnectionStatus::Connected,
            unread_count: 0,
            last_error: None,
            sync_interval_secs: 5,
            last_synced_at: None,
        };
        AccountRepository::upsert_account(&pool, &acc)
            .await
            .unwrap();

        let mgr = AccountManager::new();
        mgr.upsert(acc).await;
        let sched = SyncScheduler::new(2);
        let token_mgr = TokenManager::new();
        let store = MemoryTokenStore::default();
        store
            .save(
                "acc-preserve",
                &StoredOAuthTokens {
                    access_token: "valid-initially".into(),
                    refresh_token: Some("rt-1".into()),
                    expires_at: Utc::now() + Duration::hours(1),
                    scope: "https://www.googleapis.com/auth/gmail.modify".into(),
                },
            )
            .unwrap();

        let gmail = GmailClient::with_base_url(gmail_base);

        let report1 = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            "acc-preserve",
        )
        .await
        .unwrap();
        assert_eq!(report1.synced_messages, 1);

        *revoked_flag.lock().unwrap() = true;
        let err = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            "acc-preserve",
        )
        .await
        .unwrap_err();
        assert_eq!(err.code(), "AUTH_EXPIRED");

        let accounts = AccountRepository::list_accounts(&pool).await.unwrap();
        assert_eq!(accounts[0].status, AccountConnectionStatus::NeedsReconnect);
        let cached = EmailRepository::list_emails(&pool, Some("acc-preserve"), 50)
            .await
            .unwrap();
        assert_eq!(cached.len(), 1);
        assert_eq!(cached[0].subject, "Live Inbox Sync");

        pool.close().await;
    }

    #[tokio::test]
    async fn reconnecting_existing_account_preserves_id_and_syncs_new_messages() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("reconnect.db");
        let pool = open_encrypted_pool(&db_path, TEST_DB_KEY).await.unwrap();

        let revoked_flag = Arc::new(Mutex::new(false));
        let (token_uri, gmail_base) = spawn_mock_google_server(
            "200 OK",
            r#"{"access_token":"fresh-tok","expires_in":3600}"#,
            revoked_flag.clone(),
        )
        .await;

        let oauth_cfg = OAuthClientConfig {
            client_id: "test-client".into(),
            client_secret: None,
            project_id: "test".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".into(),
            token_uri,
            source_path: "test".into(),
        };

        let original_id = "existing-uuid-123";
        let acc = AccountSummary {
            id: original_id.into(),
            email: "user@gmail.com".into(),
            display_name: "user".into(),
            custom_label: "Business Gmail".into(),
            color: "#10b981".into(),
            avatar_url: None,
            tab_order: 0,
            status: AccountConnectionStatus::NeedsReconnect,
            unread_count: 0,
            last_error: Some("Expired".into()),
            sync_interval_secs: 5,
            last_synced_at: None,
        };
        AccountRepository::upsert_account(&pool, &acc)
            .await
            .unwrap();

        let found = AccountRepository::find_by_email(&pool, "USER@GMAIL.COM")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(found.id, original_id);

        let mgr = AccountManager::new();
        mgr.upsert(found).await;
        let sched = SyncScheduler::new(2);
        let token_mgr = TokenManager::new();
        let store = MemoryTokenStore::default();
        store
            .save(
                original_id,
                &StoredOAuthTokens {
                    access_token: "reconnected-access".into(),
                    refresh_token: Some("reconnected-refresh".into()),
                    expires_at: Utc::now() + Duration::hours(1),
                    scope: "https://www.googleapis.com/auth/gmail.modify".into(),
                },
            )
            .unwrap();

        let gmail = GmailClient::with_base_url(gmail_base);

        let r1 = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            original_id,
        )
        .await
        .unwrap();
        assert_eq!(r1.synced_messages, 1);
        assert!(!r1.used_history_api);

        let r2 = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            original_id,
        )
        .await
        .unwrap();
        assert_eq!(r2.synced_messages, 1);
        assert!(r2.used_history_api);
        assert_eq!(r2.unread_count, 2);
        assert_eq!(r2.upserted_emails.len(), 1);
        assert_eq!(r2.upserted_emails[0].subject, "History Update");

        let emails = EmailRepository::list_emails(&pool, Some(original_id), 50)
            .await
            .unwrap();
        assert_eq!(emails.len(), 2);

        pool.close().await;
    }

    #[tokio::test]
    async fn handles_history_deletes_expired_404_and_429_retry_after() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("delta_retry.db");
        let pool = open_encrypted_pool(&db_path, TEST_DB_KEY).await.unwrap();

        let phase = Arc::new(Mutex::new(0u32));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let phase_clone = phase.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let p_ref = phase_clone.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let path = req
                        .lines()
                        .next()
                        .unwrap_or("")
                        .split_whitespace()
                        .nth(1)
                        .unwrap_or("/");

                    let cur = *p_ref.lock().unwrap();
                    let (status, extra_hdr, body) = if path
                        .starts_with("/gmail/v1/users/me/history")
                    {
                        if cur == 0 {
                            // First attempt returns 429 Retry-After: 0, second succeeds with delete + duplicate add
                            *p_ref.lock().unwrap() = 1;
                            (
                                "429 Too Many Requests",
                                "Retry-After: 0\r\n",
                                r#"{"error":{"code":429,"message":"Rate limit"}}"#.to_string(),
                            )
                        } else if cur == 1 {
                            (
                                "200 OK",
                                "",
                                r#"{"history":[{"id":"301","messagesDeleted":[{"message":{"id":"m1","threadId":"t1"}}],"messagesAdded":[{"message":{"id":"m3","threadId":"t3"}},{"message":{"id":"m3","threadId":"t3"}}]}],"historyId":"305"}"#.to_string(),
                            )
                        } else {
                            // Expired historyId -> 404 triggers full reconcile
                            (
                                "404 Not Found",
                                "",
                                r#"{"error":{"code":404,"message":"History expired"}}"#.to_string(),
                            )
                        }
                    } else if path.starts_with("/gmail/v1/users/me/labels") {
                        ("200 OK", "", r#"{"labels":[]}"#.to_string())
                    } else if path.starts_with("/gmail/v1/users/me/profile") {
                        (
                            "200 OK",
                            "",
                            r#"{"emailAddress":"user@gmail.com","messagesTotal":1,"threadsTotal":1,"historyId":"400"}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/messages?") {
                        (
                            "200 OK",
                            "",
                            r#"{"messages":[{"id":"m3","threadId":"t3"}]}"#.to_string(),
                        )
                    } else if path.starts_with("/gmail/v1/users/me/messages/m3") {
                        let enc = URL_SAFE_NO_PAD.encode("Recovered");
                        (
                            "200 OK",
                            "",
                            format!(
                                r#"{{"id":"m3","threadId":"t3","labelIds":["INBOX"],"snippet":"Recovered","internalDate":"1765000200000","payload":{{"headers":[{{"name":"From","value":"Sec <sec@example.com>"}},{{"name":"To","value":"user@gmail.com"}},{{"name":"Subject","value":"After 429 & Delete"}}],"mimeType":"text/plain","body":{{"data":"{enc}"}}}}}}"#
                            ),
                        )
                    } else {
                        ("404 Not Found", "", r#"{"error":"unknown"}"#.to_string())
                    };

                    let resp = format!(
                        "HTTP/1.1 {status}\r\n{extra_hdr}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                    let _ = stream.shutdown().await;
                });
            }
        });

        let acc = AccountSummary {
            id: "acc-delta".into(),
            email: "user@gmail.com".into(),
            display_name: "user".into(),
            custom_label: "Delta".into(),
            color: "#4c8bf5".into(),
            avatar_url: None,
            tab_order: 0,
            status: AccountConnectionStatus::Connected,
            unread_count: 0,
            last_error: None,
            sync_interval_secs: 5,
            last_synced_at: None,
        };
        AccountRepository::upsert_account(&pool, &acc)
            .await
            .unwrap();
        SyncStateRepository::upsert(
            &pool,
            &SyncStateRecord {
                account_id: "acc-delta".into(),
                last_history_id: Some("300".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let mgr = AccountManager::new();
        mgr.upsert(acc).await;
        let sched = SyncScheduler::new(2);
        let token_mgr = TokenManager::new();
        let store = MemoryTokenStore::default();
        store
            .save(
                "acc-delta",
                &StoredOAuthTokens {
                    access_token: "tok".into(),
                    refresh_token: Some("rt".into()),
                    expires_at: Utc::now() + Duration::hours(1),
                    scope: "https://www.googleapis.com/auth/gmail.modify".into(),
                },
            )
            .unwrap();

        let oauth_cfg = OAuthClientConfig {
            client_id: "c".into(),
            client_secret: None,
            project_id: "p".into(),
            auth_uri: "https://accounts.google.com/o/oauth2/auth".into(),
            token_uri: format!("http://127.0.0.1:{}/token", addr.port()),
            source_path: "test".into(),
        };
        let gmail = GmailClient::with_base_url(format!(
            "http://127.0.0.1:{}/gmail/v1/users/me",
            addr.port()
        ));

        // Run 1: hits 429 Retry-After, retries, deduplicates m3, records deleted m1
        let r1 = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            "acc-delta",
        )
        .await
        .unwrap();
        assert_eq!(r1.metrics.retries, 1);
        assert_eq!(r1.synced_messages, 1);
        assert_eq!(r1.deleted_email_ids, vec!["acc-delta:m1"]);

        // Run 2: expired historyId -> 404 -> falls back to full reconcile
        *phase.lock().unwrap() = 2;
        let r2 = sync_account_with_deps(
            &pool,
            &mgr,
            &sched,
            &oauth_cfg,
            &token_mgr,
            &store,
            &gmail,
            "acc-delta",
        )
        .await
        .unwrap();
        assert!(!r2.used_history_api);
        assert_eq!(r2.synced_messages, 1);

        pool.close().await;
    }
}
