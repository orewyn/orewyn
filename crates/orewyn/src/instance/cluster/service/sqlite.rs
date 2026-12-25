//! `sqlite:storage`: the service storage in one SQLite file. A write is one
//! transaction that is synced before it returns, so a kill at any point leaves
//! every value whole.

use std::path::Path;

use anyhow::{Context as _, bail, ensure};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteSynchronous;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

use super::storage::{Answer, ServiceStorage};

pub(super) struct Sqlite(SqlitePool);

impl Sqlite {
    pub(super) async fn open(path: &Path) -> anyhow::Result<Self> {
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
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS storage \
             (key TEXT PRIMARY KEY, epoch INTEGER NOT NULL, value BLOB NOT NULL) STRICT",
        )
        .execute(&pool)
        .await
        .with_context(|| format!("preparing {}", path.display()))?;
        Ok(Self(pool))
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

    fn put<'a>(&'a self, key: &'a str, epoch: u64, value: &'a [u8]) -> Answer<'a, ()> {
        Box::pin(async move {
            ensure!(!value.is_empty(), "a value is not empty");
            let epoch = i64::try_from(epoch).context("the epoch is too large")?;
            let done = sqlx::query(
                "INSERT INTO storage (key, epoch, value) VALUES (?, ?, ?) \
                 ON CONFLICT (key) DO UPDATE SET epoch = excluded.epoch, value = excluded.value \
                 WHERE excluded.epoch >= storage.epoch",
            )
            .bind(key)
            .bind(epoch)
            .bind(value)
            .execute(&self.0)
            .await?;
            if done.rows_affected() == 0 {
                bail!("epoch {epoch} is older than the stored one of {key:?}");
            }
            Ok(())
        })
    }

    fn close(&self) -> Answer<'_, ()> {
        Box::pin(async {
            self.0.close().await;
            Ok(())
        })
    }
}
