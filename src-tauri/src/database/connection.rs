use crate::core::errors::{AppError, AppResult};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;

/// Opens the encrypted SQLCipher SQLite pool and fails closed if SQLCipher is inactive.
pub async fn open_encrypted_pool(db_path: &Path, hex_key: &str) -> AppResult<SqlitePool> {
    if hex_key.len() != 64 || !hex_key.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::SecurityViolation(
            "Invalid SQLCipher key format".into(),
        ));
    }

    // `SqliteConnectOptions::new()` pre-inserts `"key"` as the very first PRAGMA in its IndexMap,
    // ensuring SQLCipher receives `PRAGMA key = "x'<hex>'";` before any other PRAGMA or query.
    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .pragma("key", format!("\"x'{hex_key}'\""))
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5))
        .pragma("cache_size", "-8000")
        .pragma("temp_store", "MEMORY");

    let pool = SqlitePoolOptions::new()
        .max_connections(6)
        .connect_with(options)
        .await
        .map_err(|e| AppError::Database(format!("Failed to open encrypted database: {e}")))?;

    // Fail-closed encryption verification
    let row = sqlx::query("PRAGMA cipher_version;")
        .fetch_optional(&pool)
        .await
        .map_err(|e| {
            AppError::SecurityViolation(format!("SQLCipher verification query failed: {e}"))
        })?;

    let cipher_version: Option<String> = row.and_then(|r| r.try_get(0).ok());
    if cipher_version.as_deref().unwrap_or("").is_empty() {
        return Err(AppError::SecurityViolation(
            "SQLCipher is not active; refusing to operate on an unencrypted database".into(),
        ));
    }

    // Verify the key can decrypt an existing database header before running migrations
    sqlx::query("SELECT count(*) FROM sqlite_master;")
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            AppError::SecurityViolation(format!(
                "Failed to decrypt SQLCipher database with provided key: {e}"
            ))
        })?;

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::Database(format!("Database migration failed: {e}")))?;

    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const TEST_KEY_1: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const TEST_KEY_2: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

    #[tokio::test]
    async fn creates_opens_and_migrates_encrypted_database_with_fts5() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("test_encrypted.db");

        let pool = open_encrypted_pool(&db_path, TEST_KEY_1)
            .await
            .expect("should create and migrate encrypted SQLCipher database");

        // Verify accounts table exists from migration and accepts writes
        sqlx::query(
            r#"
            INSERT INTO accounts (
                id, email, display_name, custom_label, color,
                tab_order, is_enabled, status, sync_interval_secs,
                unread_count, total_messages, created_at, updated_at
            )
            VALUES ('acc-1', 'test@gmail.com', 'Test', 'Test', '#4c8bf5', 0, 1, 'connected', 120, 0, 0, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')
            "#,
        )
        .execute(&pool)
        .await
        .expect("should insert into migrated accounts table");

        // Verify FTS5 virtual table works inside encrypted SQLCipher database
        sqlx::query(
            r#"
            INSERT INTO search_index (email_id, account_id, from_text, to_text, subject, body_text, attachment_names)
            VALUES ('msg-1', 'acc-1', 'alice@example.com', 'test@gmail.com', 'Quarterly Budget', 'SQLCipher FTS5 encrypted search test', 'budget.pdf')
            "#,
        )
        .execute(&pool)
        .await
        .expect("should insert into FTS5 search_index");

        let matched_id: String = sqlx::query_scalar(
            "SELECT email_id FROM search_index WHERE search_index MATCH 'SQLCipher'",
        )
        .fetch_one(&pool)
        .await
        .expect("should query FTS5 search_index");
        assert_eq!(matched_id, "msg-1");

        pool.close().await;

        // Re-open with the same key and confirm data persists
        let reopened = open_encrypted_pool(&db_path, TEST_KEY_1)
            .await
            .expect("should reopen encrypted database with correct key");
        let email: String = sqlx::query_scalar("SELECT email FROM accounts WHERE id = 'acc-1'")
            .fetch_one(&reopened)
            .await
            .unwrap();
        assert_eq!(email, "test@gmail.com");
        reopened.close().await;
    }

    #[tokio::test]
    async fn rejects_wrong_encryption_key() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("wrong_key.db");

        let pool = open_encrypted_pool(&db_path, TEST_KEY_1).await.unwrap();
        pool.close().await;

        let err = open_encrypted_pool(&db_path, TEST_KEY_2)
            .await
            .expect_err("opening encrypted database with wrong key must fail");
        assert!(
            matches!(err, AppError::Database(_) | AppError::SecurityViolation(_)),
            "unexpected error variant: {err:?}"
        );
    }

    #[tokio::test]
    async fn database_file_on_disk_is_genuinely_encrypted() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("ciphertext_check.db");

        let pool = open_encrypted_pool(&db_path, TEST_KEY_1).await.unwrap();
        pool.close().await;

        let raw_bytes = std::fs::read(&db_path).expect("database file must exist on disk");
        assert!(!raw_bytes.is_empty());
        assert!(
            !raw_bytes.starts_with(b"SQLite format 3\0"),
            "database file header must be encrypted, not plaintext SQLite"
        );

        // Attempt to open without a key as ordinary SQLite and query sqlite_master
        let unencrypted_opts = SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(false);
        if let Ok(plain_pool) = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(unencrypted_opts)
            .await
        {
            let query_res = sqlx::query("SELECT count(*) FROM sqlite_master;")
                .fetch_one(&plain_pool)
                .await;
            assert!(
                query_res.is_err(),
                "unencrypted connection must not be able to read encrypted database"
            );
            plain_pool.close().await;
        }
    }

    #[tokio::test]
    async fn upgrades_v010_encrypted_database_preserving_existing_accounts_and_emails() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("v010_upgrade.db");

        // Create a v0.1.0 database using only 0001_initial_schema.sql
        let opts = SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true)
            .pragma("key", format!("\"x'{TEST_KEY_1}'\""))
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true);
        let v1_pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(opts)
            .await
            .unwrap();
        let v1_sql = include_str!("../../migrations/0001_initial_schema.sql");
        sqlx::raw_sql(v1_sql).execute(&v1_pool).await.unwrap();
        sqlx::query(
            "INSERT INTO accounts (id, email, display_name, custom_label, color, tab_order, is_enabled, status, sync_interval_secs, unread_count, total_messages, created_at, updated_at) VALUES ('acc-v1', 'v1@gmail.com', 'V1', 'V1', '#4c8bf5', 0, 1, 'connected', 5, 1, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
        )
        .execute(&v1_pool)
        .await
        .unwrap();
        v1_pool.close().await;

        // Upgrade via v0.2.0 open_encrypted_pool (applies 0002_snoozed_emails.sql)
        let upgraded = open_encrypted_pool(&db_path, TEST_KEY_1).await.unwrap();
        let email: String = sqlx::query_scalar("SELECT email FROM accounts WHERE id = 'acc-v1'")
            .fetch_one(&upgraded)
            .await
            .unwrap();
        assert_eq!(email, "v1@gmail.com");

        let snooze_tbl: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='snoozed_emails'",
        )
        .fetch_one(&upgraded)
        .await
        .unwrap();
        assert_eq!(snooze_tbl, 1);
        upgraded.close().await;
    }
}
