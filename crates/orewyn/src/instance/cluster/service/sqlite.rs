//! `sqlite:storage`: the service storage in one SQLite file. A write is one
//! transaction that is synced before it returns, so a kill at any point leaves
//! every value whole and every write either made or not.

use std::path::Path;

use anyhow::{Context as _, ensure};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteSynchronous;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

use super::storage::{Answer, ServiceStorage, WriteId};

pub(super) struct Sqlite(SqlitePool);

/// Opens a database file of the cluster, creating what is missing. A write is
/// synced to disk before it returns.
pub(in crate::instance::cluster) async fn open_database(
    path: &Path,
    schema: &'static [&'static str],
) -> anyhow::Result<SqlitePool> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        // `Normal` could lose the last writes when the power fails.
        .synchronous(SqliteSynchronous::Full);
    // ponytail: one connection, so calls wait in turn. Give reads a pool
    // of their own when a benchmark shows the wait.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .with_context(|| format!("opening {}", path.display()))?;
    for statement in schema {
        sqlx::query(*statement)
            .execute(&pool)
            .await
            .with_context(|| format!("preparing {}", path.display()))?;
    }
    Ok(pool)
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS storage \
     (key TEXT PRIMARY KEY, epoch INTEGER NOT NULL, value BLOB NOT NULL) STRICT",
    // The last write of each outbox, and the refused ones that may be repeated.
    "CREATE TABLE IF NOT EXISTS writers \
     (writer TEXT PRIMARY KEY, seq INTEGER NOT NULL) STRICT",
    "CREATE TABLE IF NOT EXISTS refused \
     (writer TEXT NOT NULL, seq INTEGER NOT NULL, PRIMARY KEY (writer, seq)) STRICT",
];

impl Sqlite {
    pub(super) async fn open(path: &Path) -> anyhow::Result<Self> {
        Ok(Self(open_database(path, SCHEMA).await?))
    }

    /// The write and the note that it was made are one transaction.
    async fn write(
        &self,
        write: WriteId<'_>,
        key: &str,
        epoch: u64,
        value: &[u8],
    ) -> anyhow::Result<bool> {
        ensure!(!value.is_empty(), "a value is not empty");
        let epoch = i64::try_from(epoch).context("the epoch is too large")?;
        let seq = i64::try_from(write.seq).context("the write number is too large")?;
        let oldest = i64::try_from(write.oldest).context("the write number is too large")?;
        let mut transaction = self.0.begin().await?;
        let last: Option<i64> = sqlx::query_scalar("SELECT seq FROM writers WHERE writer = ?")
            .bind(write.writer)
            .fetch_optional(&mut *transaction)
            .await?;
        if last.is_some_and(|last| seq <= last) {
            let refused: Option<i64> =
                sqlx::query_scalar("SELECT seq FROM refused WHERE writer = ? AND seq = ?")
                    .bind(write.writer)
                    .bind(seq)
                    .fetch_optional(&mut *transaction)
                    .await?;
            return Ok(refused.is_none());
        }
        let done = sqlx::query(
            "INSERT INTO storage (key, epoch, value) VALUES (?, ?, ?) \
             ON CONFLICT (key) DO UPDATE SET epoch = excluded.epoch, value = excluded.value \
             WHERE excluded.epoch >= storage.epoch",
        )
        .bind(key)
        .bind(epoch)
        .bind(value)
        .execute(&mut *transaction)
        .await?;
        let written = done.rows_affected() > 0;
        sqlx::query("DELETE FROM refused WHERE writer = ? AND seq < ?")
            .bind(write.writer)
            .bind(oldest)
            .execute(&mut *transaction)
            .await?;
        if !written {
            sqlx::query("INSERT INTO refused (writer, seq) VALUES (?, ?)")
                .bind(write.writer)
                .bind(seq)
                .execute(&mut *transaction)
                .await?;
        }
        sqlx::query(
            "INSERT INTO writers (writer, seq) VALUES (?, ?) \
             ON CONFLICT (writer) DO UPDATE SET seq = excluded.seq",
        )
        .bind(write.writer)
        .bind(seq)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(written)
    }
}

impl ServiceStorage for Sqlite {
    fn get<'a>(&'a self, key: &'a str) -> Answer<'a, Option<Vec<u8>>> {
        Box::pin(async move {
            Ok(
                sqlx::query_scalar("SELECT value FROM storage WHERE key = ?")
                    .bind(key)
                    .fetch_optional(&self.0)
                    .await?,
            )
        })
    }

    fn put<'a>(
        &'a self,
        write: WriteId<'a>,
        key: &'a str,
        epoch: u64,
        value: &'a [u8],
    ) -> Answer<'a, bool> {
        Box::pin(self.write(write, key, epoch, value))
    }

    fn close(&self) -> Answer<'_, ()> {
        Box::pin(async {
            self.0.close().await;
            Ok(())
        })
    }
}
