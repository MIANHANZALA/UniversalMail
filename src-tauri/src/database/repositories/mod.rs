use crate::accounts::account_state::{AccountConnectionStatus, AccountSummary};
use crate::core::errors::{AppError, AppResult};
use crate::database::models::{
    AccountSyncDiagnosticsDto, AttachmentDto, ContactDto, EmailBodyDto, EmailDto, LabelDto,
    SyncStateRecord,
};
use crate::gmail::labels::GmailLabel;
use crate::gmail::messages::{derive_folder_from_labels, ParsedGmailMessage};
use chrono::Utc;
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
                ORDER BY internal_date DESC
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
                ORDER BY internal_date DESC
                LIMIT ?1
                "#,
            )
            .bind(clamped_limit)
            .fetch_all(pool)
            .await
        }
        .map_err(|e| AppError::Database(format!("Failed to list emails: {e}")))?;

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
