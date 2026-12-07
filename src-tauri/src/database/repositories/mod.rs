use crate::accounts::account_state::{AccountConnectionStatus, AccountSummary};
use crate::core::errors::{AppError, AppResult};
use crate::database::models::{
    AccountSyncDiagnosticsDto, AttachmentDto, ContactDto, EmailBodyDto, EmailDto, EmailPageDto,
    LabelDto, SnoozedEmailDto, SyncStateRecord,
};
use crate::gmail::labels::GmailLabel;
use crate::gmail::messages::{derive_folder_from_labels, ParsedGmailMessage};
use crate::search::query::parse_search_query;
use crate::settings::AppSettings;
use chrono::{NaiveDate, TimeZone, Utc};
use sqlx::{QueryBuilder, Row, Sqlite, SqlitePool};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub struct AccountRepository;

fn status_to_str(status: &AccountConnectionStatus) -> &'static str {
    match status {
        AccountConnectionStatus::Connected => "connected",
        AccountConnectionStatus::Syncing => "syncing",
        AccountConnectionStatus::NeedsReconnect => "needs_reconnect",
        AccountConnectionStatus::Offline => "offline",
        AccountConnectionStatus::Error => "error",
        AccountConnectionStatus::Paused => "paused",
    }
}

fn str_to_status(raw: &str) -> AccountConnectionStatus {
    match raw {
        "syncing" => AccountConnectionStatus::Syncing,
        "needs_reconnect" => AccountConnectionStatus::NeedsReconnect,
        "offline" => AccountConnectionStatus::Offline,
        "error" => AccountConnectionStatus::Error,
        "paused" => AccountConnectionStatus::Paused,
        _ => AccountConnectionStatus::Connected,
    }
}

impl AccountRepository {
    /// Persists or updates a Gmail account record in the encrypted SQLite database.
    /// Never stores OAuth tokens or secrets.
    pub async fn upsert_account(pool: &SqlitePool, account: &AccountSummary) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let status_str = status_to_str(&account.status);

        sqlx::query(
            r#"
            INSERT INTO accounts (
                id, email, display_name, custom_label, color, avatar_url,
                tab_order, is_enabled, status, last_error, sync_interval_secs,
                unread_count, total_messages, created_at, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9, ?10, ?11, 0, ?12, ?12)
            ON CONFLICT(email) DO UPDATE SET
                display_name = excluded.display_name,
                custom_label = excluded.custom_label,
                color = excluded.color,
                status = excluded.status,
                last_error = excluded.last_error,
                sync_interval_secs = excluded.sync_interval_secs,
                unread_count = excluded.unread_count,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&account.id)
        .bind(&account.email)
        .bind(&account.display_name)
        .bind(&account.custom_label)
        .bind(&account.color)
        .bind(&account.avatar_url)
        .bind(account.tab_order)
        .bind(status_str)
        .bind(&account.last_error)
        .bind(account.sync_interval_secs as i64)
        .bind(account.unread_count as i64)
        .bind(&now)
        .execute(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to persist account: {e}")))?;

        Ok(())
    }

    pub async fn find_by_email(
        pool: &SqlitePool,
        email: &str,
    ) -> AppResult<Option<AccountSummary>> {
        let row = sqlx::query(
            r#"
            SELECT id, email, display_name, custom_label, color, avatar_url,
                   tab_order, status, last_error, sync_interval_secs, unread_count, updated_at
            FROM accounts
            WHERE LOWER(email) = LOWER(?1)
            LIMIT 1
            "#,
        )
        .bind(email)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to query account by email: {e}")))?;

        match row {
            Some(r) => Ok(Some(Self::row_to_summary(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn update_status_and_counts(
        pool: &SqlitePool,
        account_id: &str,
        status: AccountConnectionStatus,
        last_error: Option<&str>,
        unread_count: u32,
        total_messages: u32,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE accounts
            SET status = ?1, last_error = ?2, unread_count = ?3, total_messages = ?4, updated_at = ?5
            WHERE id = ?6
            "#,
        )
        .bind(status_to_str(&status))
        .bind(last_error)
        .bind(unread_count as i64)
        .bind(total_messages as i64)
        .bind(&now)
        .bind(account_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to update account status: {e}")))?;
        Ok(())
    }

    pub async fn list_accounts(pool: &SqlitePool) -> AppResult<Vec<AccountSummary>> {
        let rows = sqlx::query(
            r#"
            SELECT id, email, display_name, custom_label, color, avatar_url,
                   tab_order, status, last_error, sync_interval_secs, unread_count, updated_at
            FROM accounts
            WHERE is_enabled = 1
            ORDER BY tab_order ASC
            "#,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to load accounts: {e}")))?;

        let mut results = Vec::with_capacity(rows.len());
        for row in rows {
            results.push(Self::row_to_summary(&row)?);
        }
        Ok(results)
    }

    fn row_to_summary(row: &sqlx::sqlite::SqliteRow) -> AppResult<AccountSummary> {
        let status_raw: String = row.try_get("status").unwrap_or_else(|_| "connected".into());
        Ok(AccountSummary {
            id: row
                .try_get("id")
                .map_err(|e| AppError::Database(e.to_string()))?,
            email: row
                .try_get("email")
                .map_err(|e| AppError::Database(e.to_string()))?,
            display_name: row.try_get("display_name").unwrap_or_default(),
            custom_label: row.try_get("custom_label").unwrap_or_default(),
            color: row.try_get("color").unwrap_or_else(|_| "#4c8bf5".into()),
            avatar_url: row.try_get("avatar_url").ok(),
            tab_order: row.try_get("tab_order").unwrap_or(0),
            status: str_to_status(&status_raw),
            unread_count: row.try_get::<i64, _>("unread_count").unwrap_or(0).max(0) as u32,
            last_error: row.try_get("last_error").ok(),
            sync_interval_secs: row
                .try_get::<i64, _>("sync_interval_secs")
                .unwrap_or(120)
                .max(30) as u64,
            last_synced_at: row.try_get("updated_at").ok(),
        })
    }

    /// Permanently removes an account and all associated local records (emails, threads,
    /// labels, attachments, contacts, drafts, sync state, snoozes, FTS5 search rows, audit events)
    /// inside a single atomic transaction.
    pub async fn delete_account(pool: &SqlitePool, account_id: &str) -> AppResult<()> {
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("Failed to start account delete tx: {e}")))?;

        sqlx::query("DELETE FROM search_index WHERE account_id = ?1")
            .bind(account_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to clean search_index: {e}")))?;

        sqlx::query("DELETE FROM audit_events WHERE account_id = ?1")
            .bind(account_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to clean audit_events: {e}")))?;

        sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(account_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to delete account: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("Failed to commit account deletion: {e}")))?;
        Ok(())
    }
}

pub struct EmailRepository;

impl EmailRepository {
    pub async fn upsert_synced_email(
        pool: &SqlitePool,
        account_id: &str,
        msg: &ParsedGmailMessage,
    ) -> AppResult<()> {
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("Failed to start email upsert tx: {e}")))?;

        let thread_pk = format!("{account_id}:{}", msg.gmail_thread_id);
        let email_pk = format!("{account_id}:{}", msg.gmail_message_id);
        let now = Utc::now().to_rfc3339();
        let has_attachments = !msg.attachments.is_empty();

        sqlx::query(
            r#"
            INSERT INTO email_threads (
                id, account_id, gmail_thread_id, subject, snippet,
                message_count, unread_count, is_starred, has_attachments, last_message_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                snippet = excluded.snippet,
                is_starred = MAX(email_threads.is_starred, excluded.is_starred),
                has_attachments = MAX(email_threads.has_attachments, excluded.has_attachments),
                last_message_at = MAX(email_threads.last_message_at, excluded.last_message_at)
            "#,
        )
        .bind(&thread_pk)
        .bind(account_id)
        .bind(&msg.gmail_thread_id)
        .bind(&msg.subject)
        .bind(&msg.snippet)
        .bind(if msg.is_unread { 1i64 } else { 0i64 })
        .bind(if msg.is_starred { 1i64 } else { 0i64 })
        .bind(if has_attachments { 1i64 } else { 0i64 })
        .bind(msg.internal_date)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(format!("Failed to upsert thread: {e}")))?;

        let to_json = serde_json::to_string(&msg.to).unwrap_or_else(|_| "[]".into());
        let cc_json = serde_json::to_string(&msg.cc).unwrap_or_else(|_| "[]".into());

        sqlx::query(
            r#"
            INSERT INTO emails (
                id, account_id, thread_id, gmail_message_id, gmail_thread_id,
                rfc_message_id, from_name, from_email, to_json, cc_json, bcc_json,
                subject, snippet, body_text, body_html_sanitized, has_remote_images,
                is_unread, is_starred, is_draft, has_attachments, internal_date,
                size_estimate, synced_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '[]', ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)
            ON CONFLICT(id) DO UPDATE SET
                from_name = excluded.from_name,
                from_email = excluded.from_email,
                subject = excluded.subject,
                snippet = excluded.snippet,
                body_text = excluded.body_text,
                body_html_sanitized = excluded.body_html_sanitized,
                has_remote_images = excluded.has_remote_images,
                is_unread = excluded.is_unread,
                is_starred = excluded.is_starred,
                is_draft = excluded.is_draft,
                has_attachments = excluded.has_attachments,
                synced_at = excluded.synced_at
            "#,
        )
        .bind(&email_pk)
        .bind(account_id)
        .bind(&thread_pk)
        .bind(&msg.gmail_message_id)
        .bind(&msg.gmail_thread_id)
        .bind(&msg.rfc_message_id)
        .bind(&msg.from_name)
        .bind(&msg.from_email)
        .bind(&to_json)
        .bind(&cc_json)
        .bind(&msg.subject)
        .bind(&msg.snippet)
        .bind(&msg.body_text)
        .bind(&msg.body_html_sanitized)
        .bind(if msg.has_remote_images { 1i64 } else { 0i64 })
        .bind(if msg.is_unread { 1i64 } else { 0i64 })
        .bind(if msg.is_starred { 1i64 } else { 0i64 })
        .bind(if msg.is_draft { 1i64 } else { 0i64 })
        .bind(if has_attachments { 1i64 } else { 0i64 })
        .bind(msg.internal_date)
        .bind(msg.size_estimate)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(format!("Failed to upsert email: {e}")))?;

        // Replace label links cleanly for this message
        sqlx::query("DELETE FROM email_labels WHERE email_id = ?1")
            .bind(&email_pk)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to clear email_labels: {e}")))?;

        for gmail_label_id in &msg.label_ids {
            let label_pk = format!("{account_id}:{gmail_label_id}");
            let label_type = if matches!(
                gmail_label_id.as_str(),
                "INBOX" | "SENT" | "DRAFT" | "SPAM" | "TRASH" | "STARRED" | "UNREAD" | "IMPORTANT"
            ) {
                "system"
            } else {
                "user"
            };

            sqlx::query(
                r#"
                INSERT INTO labels (id, account_id, gmail_label_id, name, label_type)
                VALUES (?1, ?2, ?3, ?4, ?5)
                ON CONFLICT(id) DO NOTHING
                "#,
            )
            .bind(&label_pk)
            .bind(account_id)
            .bind(gmail_label_id)
            .bind(gmail_label_id)
            .bind(label_type)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to upsert label: {e}")))?;

            sqlx::query("INSERT OR IGNORE INTO email_labels (email_id, label_id) VALUES (?1, ?2)")
                .bind(&email_pk)
                .bind(&label_pk)
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(format!("Failed to link email_label: {e}")))?;
        }

        // Replace attachment metadata
        sqlx::query("DELETE FROM attachments WHERE email_id = ?1")
            .bind(&email_pk)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to clear attachments: {e}")))?;

        for att in &msg.attachments {
            sqlx::query(
                r#"
                INSERT INTO attachments (
                    id, account_id, email_id, gmail_attachment_id, filename,
                    mime_type, size_bytes, content_id, is_inline
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(account_id)
            .bind(&email_pk)
            .bind(&att.gmail_attachment_id)
            .bind(&att.filename)
            .bind(&att.mime_type)
            .bind(att.size_bytes)
            .bind(&att.content_id)
            .bind(if att.is_inline { 1i64 } else { 0i64 })
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to insert attachment: {e}")))?;
        }

        // Update FTS5 search index
        sqlx::query("DELETE FROM search_index WHERE email_id = ?1")
            .bind(&email_pk)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to clear FTS5 row: {e}")))?;

        let att_names: String = msg
            .attachments
            .iter()
            .map(|a| a.filename.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let from_text = format!("{} {}", msg.from_name, msg.from_email);
        let to_text = format!("{} {}", msg.to.join(" "), msg.cc.join(" "));

        sqlx::query(
            r#"
            INSERT INTO search_index (
                email_id, account_id, from_text, to_text, subject, body_text, attachment_names
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(&email_pk)
        .bind(account_id)
        .bind(&from_text)
        .bind(&to_text)
        .bind(&msg.subject)
        .bind(&msg.body_text)
        .bind(&att_names)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Database(format!("Failed to insert FTS5 row: {e}")))?;

        // Auto-harvest sender into contacts for autocomplete
        if !msg.from_email.trim().is_empty() {
            sqlx::query(
                r#"
                INSERT INTO contacts (id, account_id, email, display_name, interaction_count, last_interacted_at)
                VALUES (?1, ?2, ?3, ?4, 1, ?5)
                ON CONFLICT(account_id, email) DO UPDATE SET
                    display_name = CASE WHEN length(excluded.display_name) > 0 THEN excluded.display_name ELSE contacts.display_name END,
                    interaction_count = contacts.interaction_count + 1,
                    last_interacted_at = MAX(contacts.last_interacted_at, excluded.last_interacted_at)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(account_id)
            .bind(&msg.from_email)
            .bind(&msg.from_name)
            .bind(msg.internal_date)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to upsert contact: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("Failed to commit email upsert: {e}")))?;

        Ok(())
    }

    pub async fn delete_email_local(
        pool: &SqlitePool,
        account_id: &str,
        gmail_message_id: &str,
    ) -> AppResult<()> {
        let email_pk = format!("{account_id}:{gmail_message_id}");
        sqlx::query("DELETE FROM search_index WHERE email_id = ?1")
            .bind(&email_pk)
            .execute(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to delete FTS5 row: {e}")))?;
        sqlx::query("DELETE FROM emails WHERE id = ?1")
            .bind(&email_pk)
            .execute(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to delete email: {e}")))?;
        Ok(())
    }

    pub async fn count_unread_inbox(pool: &SqlitePool, account_id: &str) -> AppResult<(u32, u32)> {
        let unread: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(DISTINCT e.id)
            FROM emails e
            INNER JOIN email_labels el ON el.email_id = e.id
            INNER JOIN labels l ON l.id = el.label_id
            WHERE e.account_id = ?1 AND e.is_unread = 1 AND l.gmail_label_id = 'INBOX'
            "#,
        )
        .bind(account_id)
        .fetch_one(pool)
        .await
        .unwrap_or(0);

        let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM emails WHERE account_id = ?1")
            .bind(account_id)
            .fetch_one(pool)
            .await
            .unwrap_or(0);

        Ok((unread.max(0) as u32, total.max(0) as u32))
    }

    pub async fn get_email_dto(pool: &SqlitePool, email_pk: &str) -> AppResult<Option<EmailDto>> {
        let row = sqlx::query(
            r#"
            SELECT id, gmail_message_id, account_id, thread_id, from_name, from_email, to_json, cc_json,
                   subject, snippet, body_text, body_html_sanitized, has_remote_images,
                   is_unread, is_starred, internal_date, size_estimate
            FROM emails
            WHERE id = ?1
            LIMIT 1
            "#,
        )
        .bind(email_pk)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to load email dto: {e}")))?;

        let Some(row) = row else {
            return Ok(None);
        };
        Self::hydrate_email_row(pool, row).await.map(Some)
    }

    async fn hydrate_email_row(
        pool: &SqlitePool,
        row: sqlx::sqlite::SqliteRow,
    ) -> AppResult<EmailDto> {
        let email_id: String = row
            .try_get("id")
            .map_err(|e| AppError::Database(e.to_string()))?;

        let label_rows = sqlx::query(
            r#"
            SELECT l.gmail_label_id
            FROM email_labels el
            INNER JOIN labels l ON l.id = el.label_id
            WHERE el.email_id = ?1
            "#,
        )
        .bind(&email_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let label_ids: Vec<String> = label_rows
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("gmail_label_id").ok())
            .collect();
        let folder = derive_folder_from_labels(&label_ids);

        let att_rows = sqlx::query(
            r#"
            SELECT id, gmail_attachment_id, filename, mime_type, size_bytes, is_inline
            FROM attachments
            WHERE email_id = ?1
            "#,
        )
        .bind(&email_id)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let attachments: Vec<AttachmentDto> = att_rows
            .into_iter()
            .filter_map(|r| {
                Some(AttachmentDto {
                    id: r.try_get("id").ok()?,
                    gmail_attachment_id: r.try_get("gmail_attachment_id").unwrap_or_default(),
                    filename: r.try_get("filename").ok()?,
                    mime_type: r.try_get("mime_type").ok()?,
                    size_bytes: r.try_get("size_bytes").unwrap_or(0),
                    is_inline: r.try_get::<i64, _>("is_inline").unwrap_or(0) != 0,
                })
            })
            .collect();

        let to_raw: String = row.try_get("to_json").unwrap_or_else(|_| "[]".into());
        let cc_raw: String = row.try_get("cc_json").unwrap_or_else(|_| "[]".into());

        Ok(EmailDto {
            id: email_id,
            gmail_message_id: row.try_get("gmail_message_id").unwrap_or_default(),
            account_id: row.try_get("account_id").unwrap_or_default(),
            thread_id: row.try_get("thread_id").unwrap_or_default(),
            from_name: row.try_get("from_name").unwrap_or_default(),
            from_email: row.try_get("from_email").unwrap_or_default(),
            to: serde_json::from_str(&to_raw).unwrap_or_default(),
            cc: serde_json::from_str(&cc_raw).unwrap_or_default(),
            subject: row.try_get("subject").unwrap_or_default(),
            snippet: row.try_get("snippet").unwrap_or_default(),
            body_text: row.try_get("body_text").unwrap_or_default(),
            body_html_sanitized: row.try_get("body_html_sanitized").unwrap_or_default(),
            has_remote_images: row.try_get::<i64, _>("has_remote_images").unwrap_or(0) != 0,
            is_unread: row.try_get::<i64, _>("is_unread").unwrap_or(0) != 0,
            is_starred: row.try_get::<i64, _>("is_starred").unwrap_or(0) != 0,
            folder,
            label_ids,
            attachments,
            internal_date: row.try_get("internal_date").unwrap_or(0),
            size_estimate: row.try_get("size_estimate").unwrap_or(0),
            body_loaded: true,
        })
    }

    pub async fn get_email_body(
        pool: &SqlitePool,
        email_pk: &str,
    ) -> AppResult<Option<EmailBodyDto>> {
        let row = sqlx::query(
            r#"
            SELECT id, body_text, body_html_sanitized, has_remote_images
            FROM emails
            WHERE id = ?1
            LIMIT 1
            "#,
        )
        .bind(email_pk)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to load email body: {e}")))?;

        Ok(row.map(|r| EmailBodyDto {
            id: r.try_get("id").unwrap_or_default(),
            body_text: r.try_get("body_text").unwrap_or_default(),
            body_html_sanitized: r.try_get("body_html_sanitized").unwrap_or_default(),
            has_remote_images: r.try_get::<i64, _>("has_remote_images").unwrap_or(0) != 0,
        }))
    }

    pub async fn existing_gmail_ids(
        pool: &SqlitePool,
        account_id: &str,
        gmail_ids: &[String],
    ) -> AppResult<HashSet<String>> {
        let mut existing = HashSet::new();
        if gmail_ids.is_empty() {
            return Ok(existing);
        }

        for chunk in gmail_ids.chunks(200) {
            let mut qb: QueryBuilder<'_, Sqlite> =
                QueryBuilder::new("SELECT gmail_message_id FROM emails WHERE account_id = ");
            qb.push_bind(account_id);
            qb.push(" AND gmail_message_id IN (");
            let mut separated = qb.separated(", ");
            for id in chunk {
                separated.push_bind(id);
            }
            separated.push_unseparated(")");

            let rows =
                qb.build().fetch_all(pool).await.map_err(|e| {
                    AppError::Database(format!("Failed to check existing emails: {e}"))
                })?;
            for r in rows {
                if let Ok(gid) = r.try_get::<String, _>("gmail_message_id") {
                    existing.insert(gid);
                }
            }
        }
        Ok(existing)
    }

    async fn hydrate_metadata_rows(
        pool: &SqlitePool,
        rows: Vec<sqlx::sqlite::SqliteRow>,
    ) -> AppResult<Vec<EmailDto>> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }

        let mut email_ids: Vec<String> = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Ok(id) = row.try_get::<String, _>("id") {
                email_ids.push(id);
            }
        }

        let mut labels_by_email: HashMap<String, Vec<String>> =
            HashMap::with_capacity(email_ids.len());
        let mut atts_by_email: HashMap<String, Vec<AttachmentDto>> = HashMap::new();

        for chunk in email_ids.chunks(250) {
            let mut lqb: QueryBuilder<'_, Sqlite> = QueryBuilder::new(
                "SELECT el.email_id, l.gmail_label_id FROM email_labels el INNER JOIN labels l ON l.id = el.label_id WHERE el.email_id IN (",
            );
            let mut lsep = lqb.separated(", ");
            for id in chunk {
                lsep.push_bind(id);
            }
            lsep.push_unseparated(")");
            if let Ok(label_rows) = lqb.build().fetch_all(pool).await {
                for r in label_rows {
                    if let (Ok(eid), Ok(gid)) = (
                        r.try_get::<String, _>("email_id"),
                        r.try_get::<String, _>("gmail_label_id"),
                    ) {
                        labels_by_email.entry(eid).or_default().push(gid);
                    }
                }
            }

            let mut aqb: QueryBuilder<'_, Sqlite> = QueryBuilder::new(
                "SELECT id, email_id, gmail_attachment_id, filename, mime_type, size_bytes, is_inline FROM attachments WHERE email_id IN (",
            );
            let mut asep = aqb.separated(", ");
            for id in chunk {
                asep.push_bind(id);
            }
            asep.push_unseparated(")");
            if let Ok(att_rows) = aqb.build().fetch_all(pool).await {
                for r in att_rows {
                    if let (Ok(eid), Ok(id), Ok(filename), Ok(mime_type)) = (
                        r.try_get::<String, _>("email_id"),
                        r.try_get::<String, _>("id"),
                        r.try_get::<String, _>("filename"),
                        r.try_get::<String, _>("mime_type"),
                    ) {
                        atts_by_email.entry(eid).or_default().push(AttachmentDto {
                            id,
                            gmail_attachment_id: r
                                .try_get("gmail_attachment_id")
                                .unwrap_or_default(),
                            filename,
                            mime_type,
                            size_bytes: r.try_get("size_bytes").unwrap_or(0),
                            is_inline: r.try_get::<i64, _>("is_inline").unwrap_or(0) != 0,
                        });
                    }
                }
            }
        }

        let mut results = Vec::with_capacity(rows.len());
        for row in rows {
            let email_id: String = row
                .try_get("id")
                .map_err(|e| AppError::Database(e.to_string()))?;

            let label_ids = labels_by_email.remove(&email_id).unwrap_or_default();
            let folder = derive_folder_from_labels(&label_ids);
            let attachments = atts_by_email.remove(&email_id).unwrap_or_default();

            let to_raw: String = row.try_get("to_json").unwrap_or_else(|_| "[]".into());
            let cc_raw: String = row.try_get("cc_json").unwrap_or_else(|_| "[]".into());

            results.push(EmailDto {
                id: email_id,
                gmail_message_id: row.try_get("gmail_message_id").unwrap_or_default(),
                account_id: row.try_get("account_id").unwrap_or_default(),
                thread_id: row.try_get("thread_id").unwrap_or_default(),
                from_name: row.try_get("from_name").unwrap_or_default(),
                from_email: row.try_get("from_email").unwrap_or_default(),
                to: serde_json::from_str(&to_raw).unwrap_or_default(),
                cc: serde_json::from_str(&cc_raw).unwrap_or_default(),
                subject: row.try_get("subject").unwrap_or_default(),
                snippet: row.try_get("snippet").unwrap_or_default(),
                body_text: String::new(),
                body_html_sanitized: String::new(),
                has_remote_images: row.try_get::<i64, _>("has_remote_images").unwrap_or(0) != 0,
                is_unread: row.try_get::<i64, _>("is_unread").unwrap_or(0) != 0,
                is_starred: row.try_get::<i64, _>("is_starred").unwrap_or(0) != 0,
                folder,
                label_ids,
                attachments,
                internal_date: row.try_get("internal_date").unwrap_or(0),
                size_estimate: row.try_get("size_estimate").unwrap_or(0),
                body_loaded: false,
            });
        }

        Ok(results)
    }

    pub async fn list_emails(
        pool: &SqlitePool,
        account_id: Option<&str>,
        limit: i64,
    ) -> AppResult<Vec<EmailDto>> {
        let clamped_limit = limit.clamp(1, 500);
        let rows = if let Some(acc_id) = account_id {
            sqlx::query(
                r#"
                SELECT id, gmail_message_id, account_id, thread_id, from_name, from_email, to_json, cc_json,
                       subject, snippet, has_remote_images,
                       is_unread, is_starred, internal_date, size_estimate
                FROM emails
                WHERE account_id = ?1
                ORDER BY internal_date DESC, id DESC
                LIMIT ?2
                "#,
            )
            .bind(acc_id)
            .bind(clamped_limit)
            .fetch_all(pool)
            .await
        } else {
            sqlx::query(
                r#"
                SELECT id, gmail_message_id, account_id, thread_id, from_name, from_email, to_json, cc_json,
                       subject, snippet, has_remote_images,
                       is_unread, is_starred, internal_date, size_estimate
                FROM emails
                ORDER BY internal_date DESC, id DESC
                LIMIT ?1
                "#,
            )
            .bind(clamped_limit)
            .fetch_all(pool)
            .await
        }
        .map_err(|e| AppError::Database(format!("Failed to list emails: {e}")))?;

        Self::hydrate_metadata_rows(pool, rows).await
    }

    /// Cursor-based paginated email listing ordered by `(internal_date DESC, id DESC)`.
    pub async fn list_emails_paginated(
        pool: &SqlitePool,
        account_id: Option<&str>,
        before_date: Option<i64>,
        before_id: Option<&str>,
        limit: i64,
    ) -> AppResult<EmailPageDto> {
        let page_size = limit.clamp(1, 200);
        let mut qb: QueryBuilder<'_, Sqlite> = QueryBuilder::new(
            "SELECT e.id, e.gmail_message_id, e.account_id, e.thread_id, e.from_name, e.from_email, e.to_json, e.cc_json, e.subject, e.snippet, e.has_remote_images, e.is_unread, e.is_starred, e.internal_date, e.size_estimate FROM emails e WHERE 1=1",
        );

        if let Some(acc_id) = account_id {
            qb.push(" AND e.account_id = ");
            qb.push_bind(acc_id);
        }
        if let (Some(bd), Some(bid)) = (before_date, before_id) {
            qb.push(" AND (e.internal_date < ");
            qb.push_bind(bd);
            qb.push(" OR (e.internal_date = ");
            qb.push_bind(bd);
            qb.push(" AND e.id < ");
            qb.push_bind(bid);
            qb.push("))");
        }
        qb.push(" ORDER BY e.internal_date DESC, e.id DESC LIMIT ");
        qb.push_bind(page_size + 1);

        let mut rows = qb
            .build()
            .fetch_all(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to paginate emails: {e}")))?;

        let has_more = (rows.len() as i64) > page_size;
        if has_more {
            rows.truncate(page_size as usize);
        }

        let emails = Self::hydrate_metadata_rows(pool, rows).await?;
        let (next_cursor_date, next_cursor_id) = if has_more {
            emails
                .last()
                .map(|e| (Some(e.internal_date), Some(e.id.clone())))
                .unwrap_or((None, None))
        } else {
            (None, None)
        };

        Ok(EmailPageDto {
            emails,
            has_more,
            next_cursor_date,
            next_cursor_id,
        })
    }

    /// Database-backed FTS5 search supporting Gmail-style operators (`from:`, `to:`, `subject:`,
    /// `has:attachment`, `is:unread`, `is:read`, `is:starred`, `after:`, `before:`, `label:`)
    /// and cursor-based pagination.
    pub async fn search_emails_fts5(
        pool: &SqlitePool,
        raw_query: &str,
        account_id: Option<&str>,
        before_date: Option<i64>,
        before_id: Option<&str>,
        limit: i64,
    ) -> AppResult<EmailPageDto> {
        let trimmed = raw_query.trim();
        if trimmed.is_empty() {
            return Self::list_emails_paginated(pool, account_id, before_date, before_id, limit)
                .await;
        }

        let parsed = parse_search_query(trimmed);
        let page_size = limit.clamp(1, 200);

        let mut qb: QueryBuilder<'_, Sqlite> = QueryBuilder::new(
            "SELECT e.id, e.gmail_message_id, e.account_id, e.thread_id, e.from_name, e.from_email, e.to_json, e.cc_json, e.subject, e.snippet, e.has_remote_images, e.is_unread, e.is_starred, e.internal_date, e.size_estimate FROM emails e",
        );

        if !parsed.free_text.is_empty() {
            qb.push(" INNER JOIN search_index si ON si.email_id = e.id");
        }
        qb.push(" WHERE 1=1");

        if let Some(acc_id) = account_id {
            qb.push(" AND e.account_id = ");
            qb.push_bind(acc_id);
        }

        if !parsed.free_text.is_empty() {
            let fts_terms: Vec<String> = parsed
                .free_text
                .iter()
                .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
                .collect();
            let fts_match = fts_terms.join(" AND ");
            qb.push(" AND search_index MATCH ");
            qb.push_bind(fts_match);
        }

        if let Some(from) = &parsed.from {
            let pat = format!("%{from}%");
            qb.push(" AND (LOWER(e.from_name) LIKE ");
            qb.push_bind(pat.clone());
            qb.push(" OR LOWER(e.from_email) LIKE ");
            qb.push_bind(pat);
            qb.push(")");
        }
        if let Some(to) = &parsed.to {
            let pat = format!("%{to}%");
            qb.push(" AND (LOWER(e.to_json) LIKE ");
            qb.push_bind(pat.clone());
            qb.push(" OR LOWER(e.cc_json) LIKE ");
            qb.push_bind(pat);
            qb.push(")");
        }
        if let Some(subj) = &parsed.subject {
            let pat = format!("%{subj}%");
            qb.push(" AND LOWER(e.subject) LIKE ");
            qb.push_bind(pat);
        }
        if parsed.has_attachment {
            qb.push(" AND e.has_attachments = 1");
        }
        if parsed.is_unread {
            qb.push(" AND e.is_unread = 1");
        }
        if parsed.is_read {
            qb.push(" AND e.is_unread = 0");
        }
        if parsed.is_starred {
            qb.push(" AND e.is_starred = 1");
        }
        if let Some(after) = &parsed.after {
            if let Some(ms) = parse_date_to_utc_ms(after, false) {
                qb.push(" AND e.internal_date >= ");
                qb.push_bind(ms);
            }
        }
        if let Some(before) = &parsed.before {
            if let Some(ms) = parse_date_to_utc_ms(before, true) {
                qb.push(" AND e.internal_date <= ");
                qb.push_bind(ms);
            }
        }
        if let Some(lbl) = &parsed.label {
            let pat = format!("%{lbl}%");
            qb.push(" AND EXISTS (SELECT 1 FROM email_labels el INNER JOIN labels l ON l.id = el.label_id WHERE el.email_id = e.id AND (LOWER(l.gmail_label_id) LIKE ");
            qb.push_bind(pat.clone());
            qb.push(" OR LOWER(l.name) LIKE ");
            qb.push_bind(pat);
            qb.push("))");
        }

        if let (Some(bd), Some(bid)) = (before_date, before_id) {
            qb.push(" AND (e.internal_date < ");
            qb.push_bind(bd);
            qb.push(" OR (e.internal_date = ");
            qb.push_bind(bd);
            qb.push(" AND e.id < ");
            qb.push_bind(bid);
            qb.push("))");
        }

        qb.push(" ORDER BY e.internal_date DESC, e.id DESC LIMIT ");
        qb.push_bind(page_size + 1);

        let mut rows = qb
            .build()
            .fetch_all(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to search emails: {e}")))?;

        let has_more = (rows.len() as i64) > page_size;
        if has_more {
            rows.truncate(page_size as usize);
        }

        let emails = Self::hydrate_metadata_rows(pool, rows).await?;
        let (next_cursor_date, next_cursor_id) = if has_more {
            emails
                .last()
                .map(|e| (Some(e.internal_date), Some(e.id.clone())))
                .unwrap_or((None, None))
        } else {
            (None, None)
        };

        Ok(EmailPageDto {
            emails,
            has_more,
            next_cursor_date,
            next_cursor_id,
        })
    }

    /// Retrieves all messages in a conversation thread in chronological order (`internal_date ASC`).
    pub async fn list_thread_messages(
        pool: &SqlitePool,
        account_id: &str,
        thread_id: &str,
    ) -> AppResult<Vec<EmailDto>> {
        let rows = sqlx::query(
            r#"
            SELECT id, gmail_message_id, account_id, thread_id, from_name, from_email, to_json, cc_json,
                   subject, snippet, has_remote_images,
                   is_unread, is_starred, internal_date, size_estimate
            FROM emails
            WHERE account_id = ?1 AND thread_id = ?2
            ORDER BY internal_date ASC, id ASC
            "#,
        )
        .bind(account_id)
        .bind(thread_id)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to list thread messages: {e}")))?;

        Self::hydrate_metadata_rows(pool, rows).await
    }

    pub async fn get_email_labels(pool: &SqlitePool, email_pk: &str) -> AppResult<Vec<String>> {
        let rows = sqlx::query(
            r#"
            SELECT l.gmail_label_id
            FROM email_labels el
            INNER JOIN labels l ON l.id = el.label_id
            WHERE el.email_id = ?1
            "#,
        )
        .bind(email_pk)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to read email labels: {e}")))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| r.try_get::<String, _>("gmail_label_id").ok())
            .collect())
    }

    /// Removes `INBOX` locally when snoozing an email while preserving its `snoozed_emails` metadata.
    pub async fn remove_inbox_label_local(
        pool: &SqlitePool,
        account_id: &str,
        email_pk: &str,
    ) -> AppResult<()> {
        let inbox_label_pk = format!("{account_id}:INBOX");
        sqlx::query("DELETE FROM email_labels WHERE email_id = ?1 AND label_id = ?2")
            .bind(email_pk)
            .bind(&inbox_label_pk)
            .execute(pool)
            .await
            .map_err(|e| {
                AppError::Database(format!("Failed to remove INBOX label locally: {e}"))
            })?;
        Ok(())
    }

    /// Restores `INBOX` and original labels locally when a snoozed email wakes up.
    pub async fn restore_snoozed_email_local(
        pool: &SqlitePool,
        account_id: &str,
        email_pk: &str,
        original_labels: &[String],
        was_unread: bool,
    ) -> AppResult<()> {
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("Failed to start snooze restore tx: {e}")))?;

        let mut labels_to_restore: Vec<String> = original_labels.to_vec();
        if !labels_to_restore.iter().any(|l| l == "INBOX") {
            labels_to_restore.push("INBOX".to_string());
        }

        for gmail_label_id in &labels_to_restore {
            let label_pk = format!("{account_id}:{gmail_label_id}");
            let label_type = if matches!(
                gmail_label_id.as_str(),
                "INBOX" | "SENT" | "DRAFT" | "SPAM" | "TRASH" | "STARRED" | "UNREAD" | "IMPORTANT"
            ) {
                "system"
            } else {
                "user"
            };
            sqlx::query(
                "INSERT INTO labels (id, account_id, gmail_label_id, name, label_type) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(id) DO NOTHING",
            )
            .bind(&label_pk)
            .bind(account_id)
            .bind(gmail_label_id)
            .bind(gmail_label_id)
            .bind(label_type)
            .execute(&mut *tx)
            .await
            .map_err(|e| AppError::Database(format!("Failed to ensure label: {e}")))?;

            sqlx::query("INSERT OR IGNORE INTO email_labels (email_id, label_id) VALUES (?1, ?2)")
                .bind(email_pk)
                .bind(&label_pk)
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(format!("Failed to restore email_label: {e}")))?;
        }

        if was_unread {
            sqlx::query("UPDATE emails SET is_unread = 1 WHERE id = ?1")
                .bind(email_pk)
                .execute(&mut *tx)
                .await
                .map_err(|e| AppError::Database(format!("Failed to restore unread flag: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("Failed to commit snooze restore: {e}")))?;
        Ok(())
    }
}

fn parse_date_to_utc_ms(raw: &str, end_of_day: bool) -> Option<i64> {
    let normalized = raw.trim().replace('/', "-");
    let date = NaiveDate::parse_from_str(&normalized, "%Y-%m-%d").ok()?;
    let naive_dt = if end_of_day {
        date.and_hms_opt(23, 59, 59)?
    } else {
        date.and_hms_opt(0, 0, 0)?
    };
    Some(Utc.from_utc_datetime(&naive_dt).timestamp_millis())
}

pub struct SyncStateRepository;

impl SyncStateRepository {
    pub async fn get(pool: &SqlitePool, account_id: &str) -> AppResult<Option<SyncStateRecord>> {
        let row = sqlx::query(
            r#"
            SELECT account_id, last_history_id, initial_sync_complete, next_page_token,
                   last_sync_started_at, last_sync_completed_at, consecutive_failures,
                   next_retry_at, is_paused
            FROM synchronization_state
            WHERE account_id = ?1
            "#,
        )
        .bind(account_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to read sync state: {e}")))?;

        Ok(row.map(|r| SyncStateRecord {
            account_id: r.try_get("account_id").unwrap_or_default(),
            last_history_id: r.try_get("last_history_id").ok(),
            initial_sync_complete: r.try_get::<i64, _>("initial_sync_complete").unwrap_or(0) != 0,
            next_page_token: r.try_get("next_page_token").ok(),
            last_sync_started_at: r.try_get("last_sync_started_at").ok(),
            last_sync_completed_at: r.try_get("last_sync_completed_at").ok(),
            consecutive_failures: r.try_get("consecutive_failures").unwrap_or(0),
            next_retry_at: r.try_get("next_retry_at").ok(),
            is_paused: r.try_get::<i64, _>("is_paused").unwrap_or(0) != 0,
        }))
    }

    pub async fn upsert(pool: &SqlitePool, state: &SyncStateRecord) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO synchronization_state (
                account_id, last_history_id, initial_sync_complete, next_page_token,
                last_sync_started_at, last_sync_completed_at, consecutive_failures,
                next_retry_at, is_paused
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(account_id) DO UPDATE SET
                last_history_id = excluded.last_history_id,
                initial_sync_complete = excluded.initial_sync_complete,
                next_page_token = excluded.next_page_token,
                last_sync_started_at = excluded.last_sync_started_at,
                last_sync_completed_at = excluded.last_sync_completed_at,
                consecutive_failures = excluded.consecutive_failures,
                next_retry_at = excluded.next_retry_at,
                is_paused = excluded.is_paused
            "#,
        )
        .bind(&state.account_id)
        .bind(&state.last_history_id)
        .bind(if state.initial_sync_complete {
            1i64
        } else {
            0i64
        })
        .bind(&state.next_page_token)
        .bind(&state.last_sync_started_at)
        .bind(&state.last_sync_completed_at)
        .bind(state.consecutive_failures)
        .bind(state.next_retry_at)
        .bind(if state.is_paused { 1i64 } else { 0i64 })
        .execute(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to persist sync state: {e}")))?;
        Ok(())
    }

    pub async fn list_all_diagnostics(
        pool: &SqlitePool,
    ) -> AppResult<Vec<AccountSyncDiagnosticsDto>> {
        let rows = sqlx::query(
            r#"
            SELECT a.id AS account_id, a.email, a.custom_label, a.status, a.unread_count, a.last_error,
                   s.last_history_id, s.last_sync_completed_at, s.consecutive_failures, s.next_retry_at
            FROM accounts a
            LEFT JOIN synchronization_state s ON s.account_id = a.id
            WHERE a.is_enabled = 1
            ORDER BY a.tab_order ASC
            "#,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to load sync diagnostics: {e}")))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| {
                Some(AccountSyncDiagnosticsDto {
                    account_id: r.try_get("account_id").ok()?,
                    email: r.try_get("email").ok()?,
                    custom_label: r.try_get("custom_label").unwrap_or_default(),
                    status: r.try_get("status").unwrap_or_else(|_| "connected".into()),
                    unread_count: r.try_get::<i64, _>("unread_count").unwrap_or(0).max(0) as u32,
                    last_history_id: r.try_get("last_history_id").ok().flatten(),
                    last_sync_completed_at: r.try_get("last_sync_completed_at").ok().flatten(),
                    consecutive_failures: r
                        .try_get::<Option<i64>, _>("consecutive_failures")
                        .ok()
                        .flatten()
                        .unwrap_or(0),
                    next_retry_at: r.try_get("next_retry_at").ok().flatten(),
                    last_error: r.try_get("last_error").ok().flatten(),
                })
            })
            .collect())
    }
}

pub struct LabelRepository;

impl LabelRepository {
    pub async fn upsert_labels(
        pool: &SqlitePool,
        account_id: &str,
        labels: &[GmailLabel],
    ) -> AppResult<()> {
        for lbl in labels {
            let pk = format!("{account_id}:{}", lbl.id);
            let ltype = lbl.label_type.as_deref().unwrap_or("user");
            let bg = lbl.color.as_ref().and_then(|c| c.background_color.clone());
            let fg = lbl.color.as_ref().and_then(|c| c.text_color.clone());
            let unread = lbl.messages_unread.unwrap_or(0);
            let total = lbl.messages_total.unwrap_or(0);

            sqlx::query(
                r#"
                INSERT INTO labels (
                    id, account_id, gmail_label_id, name, label_type,
                    color_bg, color_text, messages_unread, messages_total
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name,
                    color_bg = excluded.color_bg,
                    color_text = excluded.color_text,
                    messages_unread = excluded.messages_unread,
                    messages_total = excluded.messages_total
                "#,
            )
            .bind(&pk)
            .bind(account_id)
            .bind(&lbl.id)
            .bind(&lbl.name)
            .bind(ltype)
            .bind(bg)
            .bind(fg)
            .bind(unread)
            .bind(total)
            .execute(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to upsert label: {e}")))?;
        }
        Ok(())
    }

    pub async fn list_user_labels(
        pool: &SqlitePool,
        account_id: Option<&str>,
    ) -> AppResult<Vec<LabelDto>> {
        let rows = if let Some(acc) = account_id {
            sqlx::query(
                r#"
                SELECT id, account_id, gmail_label_id, name, label_type, color_bg, messages_unread
                FROM labels
                WHERE account_id = ?1 AND label_type = 'user'
                ORDER BY name ASC
                "#,
            )
            .bind(acc)
            .fetch_all(pool)
            .await
        } else {
            sqlx::query(
                r#"
                SELECT id, account_id, gmail_label_id, name, label_type, color_bg, messages_unread
                FROM labels
                WHERE label_type = 'user'
                ORDER BY name ASC
                "#,
            )
            .fetch_all(pool)
            .await
        }
        .map_err(|e| AppError::Database(format!("Failed to list labels: {e}")))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| {
                Some(LabelDto {
                    id: r.try_get("id").ok()?,
                    account_id: r.try_get("account_id").ok()?,
                    gmail_label_id: r.try_get("gmail_label_id").ok()?,
                    name: r.try_get("name").ok()?,
                    label_type: r.try_get("label_type").unwrap_or_else(|_| "user".into()),
                    color: r
                        .try_get::<Option<String>, _>("color_bg")
                        .ok()
                        .flatten()
                        .unwrap_or_else(|| "#4c8bf5".into()),
                    unread_count: r.try_get::<i64, _>("messages_unread").unwrap_or(0).max(0) as u32,
                })
            })
            .collect())
    }
}

pub struct ContactRepository;

impl ContactRepository {
    pub async fn list_contacts(
        pool: &SqlitePool,
        query: &str,
        limit: i64,
    ) -> AppResult<Vec<ContactDto>> {
        let pattern = format!("%{}%", query.trim());
        let rows = sqlx::query(
            r#"
            SELECT email, display_name, MAX(interaction_count) AS interaction_count
            FROM contacts
            WHERE email LIKE ?1 OR display_name LIKE ?1
            GROUP BY LOWER(email)
            ORDER BY interaction_count DESC, last_interacted_at DESC
            LIMIT ?2
            "#,
        )
        .bind(&pattern)
        .bind(limit.clamp(1, 50))
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to list contacts: {e}")))?;

        Ok(rows
            .into_iter()
            .filter_map(|r| {
                Some(ContactDto {
                    email: r.try_get("email").ok()?,
                    display_name: r.try_get("display_name").unwrap_or_default(),
                    interaction_count: r.try_get("interaction_count").unwrap_or(1),
                })
            })
            .collect())
    }
}

pub struct SettingsRepository;

impl SettingsRepository {
    pub async fn load(pool: &SqlitePool) -> AppResult<AppSettings> {
        let row = sqlx::query(
            "SELECT value_json FROM application_settings WHERE key = 'app_settings' LIMIT 1",
        )
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to load settings: {e}")))?;

        match row {
            Some(r) => {
                let raw: String = r.try_get("value_json").unwrap_or_else(|_| "{}".into());
                Ok(serde_json::from_str::<AppSettings>(&raw).unwrap_or_default())
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub async fn save(pool: &SqlitePool, settings: &AppSettings) -> AppResult<()> {
        let json = serde_json::to_string(settings)
            .map_err(|e| AppError::Database(format!("Failed to serialize settings: {e}")))?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO application_settings (key, value_json, updated_at)
            VALUES ('app_settings', ?1, ?2)
            ON CONFLICT(key) DO UPDATE SET
                value_json = excluded.value_json,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(&json)
        .bind(&now)
        .execute(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to save settings: {e}")))?;
        Ok(())
    }
}

pub struct SnoozeRepository;

impl SnoozeRepository {
    pub async fn upsert_snooze(
        pool: &SqlitePool,
        email_id: &str,
        account_id: &str,
        wake_at_utc: i64,
        original_labels: &[String],
        was_unread: bool,
    ) -> AppResult<()> {
        let labels_json = serde_json::to_string(original_labels).unwrap_or_else(|_| "[]".into());
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO snoozed_emails (
                email_id, account_id, wake_at_utc, original_labels_json, was_unread, created_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(email_id) DO UPDATE SET
                wake_at_utc = excluded.wake_at_utc,
                original_labels_json = excluded.original_labels_json,
                was_unread = excluded.was_unread
            "#,
        )
        .bind(email_id)
        .bind(account_id)
        .bind(wake_at_utc)
        .bind(&labels_json)
        .bind(if was_unread { 1i64 } else { 0i64 })
        .bind(&now)
        .execute(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to persist snooze: {e}")))?;
        Ok(())
    }

    pub async fn delete_snooze(pool: &SqlitePool, email_id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM snoozed_emails WHERE email_id = ?1")
            .bind(email_id)
            .execute(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to delete snooze: {e}")))?;
        Ok(())
    }

    pub async fn list_active_snoozes(pool: &SqlitePool) -> AppResult<Vec<SnoozedEmailDto>> {
        let rows = sqlx::query(
            r#"
            SELECT email_id, account_id, wake_at_utc, original_labels_json, was_unread
            FROM snoozed_emails
            ORDER BY wake_at_utc ASC
            "#,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to list snoozes: {e}")))?;

        Ok(rows.into_iter().filter_map(Self::row_to_dto).collect())
    }

    pub async fn list_due_snoozes(
        pool: &SqlitePool,
        now_utc_ms: i64,
    ) -> AppResult<Vec<SnoozedEmailDto>> {
        let rows = sqlx::query(
            r#"
            SELECT email_id, account_id, wake_at_utc, original_labels_json, was_unread
            FROM snoozed_emails
            WHERE wake_at_utc <= ?1
            ORDER BY wake_at_utc ASC
            "#,
        )
        .bind(now_utc_ms)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Database(format!("Failed to query due snoozes: {e}")))?;

        Ok(rows.into_iter().filter_map(Self::row_to_dto).collect())
    }

    pub async fn next_wake_at_utc(pool: &SqlitePool) -> AppResult<Option<i64>> {
        let next: Option<i64> = sqlx::query_scalar("SELECT MIN(wake_at_utc) FROM snoozed_emails")
            .fetch_one(pool)
            .await
            .map_err(|e| AppError::Database(format!("Failed to query next snooze: {e}")))?;
        Ok(next)
    }

    fn row_to_dto(r: sqlx::sqlite::SqliteRow) -> Option<SnoozedEmailDto> {
        let raw_labels: String = r
            .try_get("original_labels_json")
            .unwrap_or_else(|_| "[]".into());
        Some(SnoozedEmailDto {
            email_id: r.try_get("email_id").ok()?,
            account_id: r.try_get("account_id").ok()?,
            wake_at_utc: r.try_get("wake_at_utc").ok()?,
            original_labels: serde_json::from_str(&raw_labels).unwrap_or_default(),
            was_unread: r.try_get::<i64, _>("was_unread").unwrap_or(0) != 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::connection::open_encrypted_pool;
    use crate::gmail::messages::ParsedAttachment;
    use tempfile::tempdir;

    const TEST_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn sample_account(id: &str, email: &str, order: i32) -> AccountSummary {
        AccountSummary {
            id: id.into(),
            email: email.into(),
            display_name: id.into(),
            custom_label: id.into(),
            color: "#4c8bf5".into(),
            avatar_url: None,
            tab_order: order,
            status: AccountConnectionStatus::Connected,
            unread_count: 0,
            last_error: None,
            sync_interval_secs: 5,
            last_synced_at: None,
        }
    }

    fn sample_msg(
        gid: &str,
        thread: &str,
        from_name: &str,
        from_email: &str,
        subject: &str,
        body: &str,
        date_ms: i64,
        unread: bool,
        starred: bool,
        has_att: bool,
    ) -> ParsedGmailMessage {
        ParsedGmailMessage {
            gmail_message_id: gid.into(),
            gmail_thread_id: thread.into(),
            rfc_message_id: None,
            from_name: from_name.into(),
            from_email: from_email.into(),
            to: vec!["me@gmail.com".into()],
            cc: vec![],
            subject: subject.into(),
            snippet: body.chars().take(60).collect(),
            body_text: body.into(),
            body_html_sanitized: format!("<p>{body}</p>"),
            has_remote_images: false,
            is_unread: unread,
            is_starred: starred,
            is_draft: false,
            folder: "inbox".into(),
            label_ids: {
                let mut l = vec!["INBOX".to_string()];
                if unread {
                    l.push("UNREAD".to_string());
                }
                if starred {
                    l.push("STARRED".to_string());
                }
                l
            },
            attachments: if has_att {
                vec![ParsedAttachment {
                    gmail_attachment_id: "att-1".into(),
                    filename: "budget.pdf".into(),
                    mime_type: "application/pdf".into(),
                    size_bytes: 1024,
                    content_id: None,
                    is_inline: false,
                }]
            } else {
                vec![]
            },
            internal_date: date_ms,
            size_estimate: 2048,
        }
    }

    #[tokio::test]
    async fn account_deletion_cascades_cleanly_and_preserves_other_accounts() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("delete_acc.db");
        let pool = open_encrypted_pool(&db, TEST_KEY).await.unwrap();

        let a1 = sample_account("acc-1", "one@gmail.com", 0);
        let a2 = sample_account("acc-2", "two@gmail.com", 1);
        AccountRepository::upsert_account(&pool, &a1).await.unwrap();
        AccountRepository::upsert_account(&pool, &a2).await.unwrap();

        let m1 = sample_msg(
            "m1",
            "t1",
            "Alice",
            "alice@ex.com",
            "Secret A1",
            "Body A1",
            1000,
            true,
            false,
            true,
        );
        let m2 = sample_msg(
            "m2",
            "t2",
            "Bob",
            "bob@ex.com",
            "Keep A2",
            "Body A2",
            2000,
            false,
            false,
            false,
        );
        EmailRepository::upsert_synced_email(&pool, "acc-1", &m1)
            .await
            .unwrap();
        EmailRepository::upsert_synced_email(&pool, "acc-2", &m2)
            .await
            .unwrap();

        AccountRepository::delete_account(&pool, "acc-1")
            .await
            .unwrap();
        pool.close().await;

        // Re-open encrypted DB and verify acc-1 never returns and acc-2 is intact
        let reopened = open_encrypted_pool(&db, TEST_KEY).await.unwrap();
        let accounts = AccountRepository::list_accounts(&reopened).await.unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].id, "acc-2");

        let fts_a1 = EmailRepository::search_emails_fts5(&reopened, "Secret", None, None, None, 20)
            .await
            .unwrap();
        assert!(fts_a1.emails.is_empty());

        let fts_a2 = EmailRepository::search_emails_fts5(&reopened, "Keep", None, None, None, 20)
            .await
            .unwrap();
        assert_eq!(fts_a2.emails.len(), 1);
        reopened.close().await;
    }

    #[tokio::test]
    async fn settings_and_snoozes_persist_and_recover_across_restart() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("settings_snooze.db");
        let pool = open_encrypted_pool(&db, TEST_KEY).await.unwrap();

        let mut s = AppSettings::default();
        s.theme = "light".into();
        s.sync_profile = "battery".into();
        s.default_sync_interval_secs = 30;
        s.background_sync_enabled = false;
        SettingsRepository::save(&pool, &s).await.unwrap();

        let acc = sample_account("acc-1", "one@gmail.com", 0);
        AccountRepository::upsert_account(&pool, &acc)
            .await
            .unwrap();
        let m1 = sample_msg(
            "m1",
            "t1",
            "Alice",
            "alice@ex.com",
            "Snooze 1",
            "Wake me",
            1000,
            true,
            false,
            false,
        );
        let m2 = sample_msg(
            "m2",
            "t2",
            "Bob",
            "bob@ex.com",
            "Snooze 2",
            "Later",
            2000,
            false,
            false,
            false,
        );
        EmailRepository::upsert_synced_email(&pool, "acc-1", &m1)
            .await
            .unwrap();
        EmailRepository::upsert_synced_email(&pool, "acc-1", &m2)
            .await
            .unwrap();

        // UTC timestamps: m1 already expired, m2 in future
        SnoozeRepository::upsert_snooze(
            &pool,
            "acc-1:m1",
            "acc-1",
            1_000_000,
            &["INBOX".into(), "UNREAD".into()],
            true,
        )
        .await
        .unwrap();
        SnoozeRepository::upsert_snooze(
            &pool,
            "acc-1:m2",
            "acc-1",
            9_999_999_999_999,
            &["INBOX".into()],
            false,
        )
        .await
        .unwrap();
        EmailRepository::remove_inbox_label_local(&pool, "acc-1", "acc-1:m1")
            .await
            .unwrap();
        pool.close().await;

        let reopened = open_encrypted_pool(&db, TEST_KEY).await.unwrap();
        let loaded_settings = SettingsRepository::load(&reopened).await.unwrap();
        assert_eq!(loaded_settings.theme, "light");
        assert_eq!(loaded_settings.sync_profile, "battery");
        assert!(!loaded_settings.background_sync_enabled);

        let due = SnoozeRepository::list_due_snoozes(&reopened, 2_000_000)
            .await
            .unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].email_id, "acc-1:m1");
        assert!(due[0].was_unread);

        EmailRepository::restore_snoozed_email_local(
            &reopened,
            "acc-1",
            "acc-1:m1",
            &due[0].original_labels,
            due[0].was_unread,
        )
        .await
        .unwrap();
        SnoozeRepository::delete_snooze(&reopened, "acc-1:m1")
            .await
            .unwrap();

        let labels = EmailRepository::get_email_labels(&reopened, "acc-1:m1")
            .await
            .unwrap();
        assert!(labels.contains(&"INBOX".to_string()));
        assert_eq!(
            SnoozeRepository::list_active_snoozes(&reopened)
                .await
                .unwrap()
                .len(),
            1
        );
        reopened.close().await;
    }

    #[tokio::test]
    async fn fts5_search_operators_pagination_and_threads_work() {
        let dir = tempdir().unwrap();
        let db = dir.path().join("fts_page.db");
        let pool = open_encrypted_pool(&db, TEST_KEY).await.unwrap();

        AccountRepository::upsert_account(&pool, &sample_account("acc-1", "one@gmail.com", 0))
            .await
            .unwrap();

        for i in 0..12 {
            let thr = if i < 3 {
                "thr-shared".to_string()
            } else {
                format!("thr-{i}")
            };
            let m = sample_msg(
                &format!("m{i}"),
                &thr,
                if i % 2 == 0 { "Elena" } else { "Marcus" },
                if i % 2 == 0 {
                    "elena@vc.io"
                } else {
                    "marcus@dev.io"
                },
                &format!("Quarterly Report #{i}"),
                &format!("Encrypted FTS5 body token_{i}"),
                1_700_000_000_000 + (i as i64) * 1000,
                i % 2 == 0,
                i == 4,
                i == 4,
            );
            EmailRepository::upsert_synced_email(&pool, "acc-1", &m)
                .await
                .unwrap();
        }

        // Pagination without duplicates
        let p1 = EmailRepository::list_emails_paginated(&pool, Some("acc-1"), None, None, 5)
            .await
            .unwrap();
        assert_eq!(p1.emails.len(), 5);
        assert!(p1.has_more);

        let p2 = EmailRepository::list_emails_paginated(
            &pool,
            Some("acc-1"),
            p1.next_cursor_date,
            p1.next_cursor_id.as_deref(),
            5,
        )
        .await
        .unwrap();
        assert_eq!(p2.emails.len(), 5);
        assert!(p2.has_more);

        let ids1: HashSet<_> = p1.emails.iter().map(|e| e.id.as_str()).collect();
        let ids2: HashSet<_> = p2.emails.iter().map(|e| e.id.as_str()).collect();
        assert!(ids1.is_disjoint(&ids2));

        // FTS5 + operators
        let fts = EmailRepository::search_emails_fts5(
            &pool,
            "from:elena is:starred has:attachment token_4",
            None,
            None,
            None,
            20,
        )
        .await
        .unwrap();
        assert_eq!(fts.emails.len(), 1);
        assert_eq!(fts.emails[0].gmail_message_id, "m4");

        // Thread ordering (chronological)
        let thread = EmailRepository::list_thread_messages(&pool, "acc-1", "acc-1:thr-shared")
            .await
            .unwrap();
        assert_eq!(thread.len(), 3);
        assert!(thread[0].internal_date < thread[1].internal_date);
        assert!(thread[1].internal_date < thread[2].internal_date);

        pool.close().await;
    }
}
