//! `sqlite:storage`: the service storage in one SQLite file. A write is one
//! transaction that is synced before it returns, so a kill at any point leaves
//! every value whole and every write either made or not.

mod rows;

use std::path::Path;

use anyhow::{Context as _, ensure};
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteSynchronous;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

use self::rows::{current, store, unhold};
use super::storage::{Answer, Claim, ServiceStorage, WriteId};
use crate::model::access::SHARED;

pub(super) struct Sqlite(SqlitePool);

/// Opens a database file of the cluster, creating what is missing. A write is
/// synced to disk before it returns.
pub(in crate::instance::cluster) async fn open_database(
    path: &Path,
    schema: &'static [&'static str],
) -> anyhow::Result<SqlitePool> {
    create_private(path).with_context(|| format!("creating {}", path.display()))?;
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

/// Creates a missing database file for the instance user only; `SQLite` gives
/// its WAL files the same mode. A file that exists is not opened: closing it
/// would drop the locks of a connection that this process holds on it.
fn create_private(path: &Path) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    // ponytail: on Windows the file takes the folder's access list; set an
    // owner-only list there when Windows clusters are supported.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => Err(e),
        _ => Ok(()),
    }
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS storage \
     (key TEXT PRIMARY KEY, epoch INTEGER NOT NULL, value BLOB NOT NULL) STRICT",
    // The last write of each outbox, and the refused ones that may be repeated.
    "CREATE TABLE IF NOT EXISTS writers \
     (writer TEXT PRIMARY KEY, seq INTEGER NOT NULL) STRICT",
    // Who holds a claimed key. A claimed key that was never written has an
    // empty value in `storage`, which keeps its epoch.
    "CREATE TABLE IF NOT EXISTS holders \
     (key TEXT PRIMARY KEY, holder TEXT NOT NULL) STRICT",
    "CREATE TABLE IF NOT EXISTS refused \
     (writer TEXT NOT NULL, seq INTEGER NOT NULL, PRIMARY KEY (writer, seq)) STRICT",
];

impl Sqlite {
    pub(super) async fn open(path: &Path) -> anyhow::Result<Self> {
        Ok(Self(open_database(path, SCHEMA).await?))
    }

    async fn take(
        &self,
        key: &str,
        holder: &str,
        gone: &(dyn Fn(&str) -> bool + Send + Sync),
    ) -> anyhow::Result<Claim> {
        // A claim raises the epoch, and these are always written with 0.
        ensure!(
            !key.starts_with(SHARED),
            "an entry of an access list has no holder"
        );
        let mut transaction = self.0.begin().await?;
        let held: Option<String> = sqlx::query_scalar("SELECT holder FROM holders WHERE key = ?")
            .bind(key)
            .fetch_optional(&mut *transaction)
            .await?;
        if let Some(by) = held.filter(|by| by != holder && !gone(by)) {
            return Ok(Claim::Held { by });
        }
        let (epoch, value): (i64, Vec<u8>) = sqlx::query_as(
            "INSERT INTO storage (key, epoch, value) VALUES (?, 1, x'') \
             ON CONFLICT (key) DO UPDATE SET epoch = storage.epoch + 1 \
             RETURNING epoch, value",
        )
        .bind(key)
        .fetch_one(&mut *transaction)
        .await?;
        sqlx::query(
            "INSERT INTO holders (key, holder) VALUES (?, ?) \
             ON CONFLICT (key) DO UPDATE SET holder = excluded.holder",
        )
        .bind(key)
        .bind(holder)
        .execute(&mut *transaction)
        .await?;
        transaction.commit().await?;
        Ok(Claim::Taken {
            epoch: u64::try_from(epoch)?,
            value: Some(value).filter(|value| !value.is_empty()),
        })
    }

    /// The write, or the release if there is no value, and the note that it
    /// was made are one transaction.
    async fn write(
        &self,
        write: WriteId<'_>,
        key: &str,
        epoch: u64,
        value: Option<&[u8]>,
    ) -> anyhow::Result<bool> {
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
        let written = current(&mut transaction, key, epoch).await?;
        if written {
            match value {
                Some(value) => store(&mut transaction, key, epoch, value).await?,
                None => unhold(&mut transaction, key).await?,
            }
        }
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
                sqlx::query_scalar("SELECT value FROM storage WHERE key = ? AND value != x''")
                    .bind(key)
                    .fetch_optional(&self.0)
                    .await?,
            )
        })
    }

    fn keys<'a>(&'a self, prefix: &'a str) -> Answer<'a, Vec<String>> {
        Box::pin(async move {
            // No key sorts after the prefix with the last character behind it.
            Ok(sqlx::query_scalar(
                "SELECT key FROM storage WHERE key >= ? AND key < ? AND value != x'' \
                 ORDER BY key",
            )
            .bind(prefix)
            .bind(format!("{prefix}{}", char::MAX))
            .fetch_all(&self.0)
            .await?)
        })
    }

    fn put<'a>(
        &'a self,
        write: WriteId<'a>,
        key: &'a str,
        epoch: u64,
        value: &'a [u8],
    ) -> Answer<'a, bool> {
        Box::pin(async move {
            ensure!(!value.is_empty(), "a value is not empty");
            self.write(write, key, epoch, Some(value)).await
        })
    }

    fn claim<'a>(
        &'a self,
        key: &'a str,
        holder: &'a str,
        gone: &'a (dyn Fn(&str) -> bool + Send + Sync),
    ) -> Answer<'a, Claim> {
        Box::pin(self.take(key, holder, gone))
    }

    fn release<'a>(&'a self, write: WriteId<'a>, key: &'a str, epoch: u64) -> Answer<'a, bool> {
        Box::pin(self.write(write, key, epoch, None))
    }

    fn close(&self) -> Answer<'_, ()> {
        Box::pin(async {
            self.0.close().await;
            Ok(())
        })
    }
}
