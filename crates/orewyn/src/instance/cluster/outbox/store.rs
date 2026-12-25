//! The file of an outbox: the writes that the service instance has not
//! answered, in their order.

use std::path::Path;

use anyhow::Context as _;
use sqlx::SqlitePool;

use crate::instance::cluster::service::open_database;

const SCHEMA: &[&str] = &[
    // `AUTOINCREMENT`: a number is never used again, also after its write is
    // gone, or the service instance would take a new write for a repeated one.
    "CREATE TABLE IF NOT EXISTS outbox \
     (seq INTEGER PRIMARY KEY AUTOINCREMENT, key TEXT NOT NULL, \
     epoch INTEGER NOT NULL, value BLOB NOT NULL) STRICT",
    "CREATE TABLE IF NOT EXISTS stream \
     (one INTEGER PRIMARY KEY CHECK (one = 1), id TEXT NOT NULL) STRICT",
    // The keys that may be held, so that a restart gives them back.
    "CREATE TABLE IF NOT EXISTS holds (key TEXT PRIMARY KEY) STRICT",
];

/// What a row takes besides its key and value.
const ROW: usize = 64;

/// What a waiting write counts towards the size of the outbox.
pub(super) const fn size(key: &str, value: &[u8]) -> usize {
    ROW.saturating_add(key.len()).saturating_add(value.len())
}

/// One waiting write.
pub(super) struct Entry {
    pub(super) seq: u64,
    pub(super) key: String,
    pub(super) epoch: u64,
    pub(super) value: Vec<u8>,
}

pub(super) struct Store(SqlitePool);

impl Store {
    /// Opens the file, and gives the name of its stream of numbers.
    pub(super) async fn open(path: &Path) -> anyhow::Result<(Self, String)> {
        let pool = open_database(path, SCHEMA).await?;
        // A new file is a new stream, whose numbers start over.
        let mut id = [0; 16];
        aws_lc_rs::rand::fill(&mut id).context("no random bytes")?;
        sqlx::query("INSERT OR IGNORE INTO stream (one, id) VALUES (1, ?)")
            .bind(format!("{:032x}", u128::from_le_bytes(id)))
            .execute(&pool)
            .await?;
        let stream = sqlx::query_scalar("SELECT id FROM stream")
            .fetch_one(&pool)
            .await?;
        Ok((Self(pool), stream))
    }

    /// The size of the waiting writes, as [`size`] counts it.
    pub(super) async fn bytes(&self) -> anyhow::Result<usize> {
        let bytes: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(? + LENGTH(CAST(key AS BLOB)) + LENGTH(value)), 0) FROM outbox",
        )
        .bind(i64::try_from(ROW)?)
        .fetch_one(&self.0)
        .await?;
        Ok(usize::try_from(bytes)?)
    }

    /// The number of the last waiting write, or 0 if none waits.
    pub(super) async fn last(&self) -> anyhow::Result<u64> {
        let last: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(seq), 0) FROM outbox")
            .fetch_one(&self.0)
            .await?;
        Ok(u64::try_from(last)?)
    }

    /// Adds a write, which is on disk when this returns, and gives its number.
    pub(super) async fn push(&self, key: &str, epoch: u64, value: &[u8]) -> anyhow::Result<u64> {
        let epoch = i64::try_from(epoch).context("the epoch is too large")?;
        let done = sqlx::query("INSERT INTO outbox (key, epoch, value) VALUES (?, ?, ?)")
            .bind(key)
            .bind(epoch)
            .bind(value)
            .execute(&self.0)
            .await?;
        Ok(u64::try_from(done.last_insert_rowid())?)
    }

    /// The first waiting write with a number over `after`.
    pub(super) async fn next(&self, after: u64) -> anyhow::Result<Option<Entry>> {
        let row: Option<(i64, String, i64, Vec<u8>)> = sqlx::query_as(
            "SELECT seq, key, epoch, value FROM outbox WHERE seq > ? ORDER BY seq LIMIT 1",
        )
        .bind(i64::try_from(after)?)
        .fetch_optional(&self.0)
        .await?;
        row.map(|(seq, key, epoch, value)| {
            Ok(Entry {
                seq: u64::try_from(seq)?,
                key,
                epoch: u64::try_from(epoch)?,
                value,
            })
        })
        .transpose()
    }

    /// Forgets an answered write, and gives its [`size`].
    pub(super) async fn remove(&self, seq: u64) -> anyhow::Result<usize> {
        let bytes: Option<i64> = sqlx::query_scalar(
            "DELETE FROM outbox WHERE seq = ? \
             RETURNING ? + LENGTH(CAST(key AS BLOB)) + LENGTH(value)",
        )
        .bind(i64::try_from(seq)?)
        .bind(i64::try_from(ROW)?)
        .fetch_optional(&self.0)
        .await?;
        Ok(usize::try_from(bytes.unwrap_or(0))?)
    }

    /// Notes that `key` may be held by this instance.
    pub(super) async fn note_hold(&self, key: &str) -> anyhow::Result<()> {
        sqlx::query("INSERT OR IGNORE INTO holds (key) VALUES (?)")
            .bind(key)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    pub(super) async fn drop_hold(&self, key: &str) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM holds WHERE key = ?")
            .bind(key)
            .execute(&self.0)
            .await?;
        Ok(())
    }

    pub(super) async fn holds(&self) -> anyhow::Result<Vec<String>> {
        Ok(sqlx::query_scalar("SELECT key FROM holds")
            .fetch_all(&self.0)
            .await?)
    }
}
