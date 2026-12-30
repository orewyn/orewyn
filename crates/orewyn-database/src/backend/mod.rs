//! One pool of one database. The three drivers share no useful trait for
//! dynamic rows, so the code they have in common is written once, as a macro.

mod abandon;
mod mysql;
mod postgres;
#[cfg(unix)]
mod relay;
#[cfg(not(unix))]
#[path = "relay/none.rs"]
mod relay;
mod sqlite;

pub(crate) use abandon::Abandon;
pub(crate) use sqlite::deadline;

use std::sync::Arc;

use orewyn_shared::world::db::{Output, Statement};

use orewyn_model::clock::Clock;

use crate::config::is_loopback;
use crate::error::Error;
use crate::limits::Limits;
use crate::namespace::Namespace;
use crate::url::Kind;
use relay::Relay;

/// The host of a database on another machine whose TLS mode does not verify
/// the server, so that anyone on the path can pose as it (CWE-295).
pub(crate) fn unverified_host(url: &str, kind: Kind) -> Option<String> {
    let host = match kind {
        Kind::Sqlite => None,
        Kind::MySql => mysql::unverified_host(url),
        Kind::Postgres => postgres::unverified_host(url),
    }?;
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    (!is_loopback(bare)).then_some(host)
}

/// The connections to one schema of one database.
pub(crate) enum Pool {
    Sqlite(sqlx::SqlitePool, Arc<dyn Clock>),
    MySql(sqlx::MySqlPool, Option<Relay>),
    Postgres(sqlx::PgPool, Option<Relay>),
}

impl Pool {
    pub(crate) async fn open(
        url: &str,
        kind: Kind,
        schema: Option<&str>,
        limits: &Limits,
        clock: &Arc<dyn Clock>,
    ) -> Result<Self, Error> {
        Ok(match kind {
            Kind::Sqlite => {
                let pool = sqlite::open(url, schema, limits, &**clock).await?;
                Self::Sqlite(pool, Arc::clone(clock))
            }
            Kind::MySql => {
                let (pool, relay) = mysql::open(url, schema, limits, clock).await?;
                Self::MySql(pool, relay)
            }
            Kind::Postgres => {
                let (pool, relay) = postgres::open(url, schema, limits, clock).await?;
                Self::Postgres(pool, relay)
            }
        })
    }

    /// The reason for `error`, when the relay knows a better one.
    pub(crate) fn explain(&self, error: Error) -> Error {
        match self {
            Self::MySql(_, Some(relay)) | Self::Postgres(_, Some(relay)) => relay.explain(error),
            _ => error,
        }
    }

    /// Runs the statements in one transaction.
    pub(crate) async fn batch(
        &self,
        ns: &Namespace,
        statements: Vec<Statement>,
        limits: &Limits,
    ) -> Result<Vec<Output>, Error> {
        match self {
            Self::Sqlite(p, clock) => sqlite::batch(p, ns, statements, limits, clock).await,
            Self::MySql(p, _) => mysql::batch(p, ns, statements, limits).await,
            Self::Postgres(p, _) => postgres::batch(p, ns, statements, limits).await,
        }
    }
}

/// What one reply may still hold.
struct Budget<'a> {
    limits: &'a Limits,
    rows: usize,
    bytes: usize,
}

impl Budget<'_> {
    /// Counts one row from the length of each of its texts and bytes, so
    /// that a row over the limit is refused before the host copies it.
    fn add(&mut self, sizes: impl Iterator<Item = Result<usize, Error>>) -> Result<(), Error> {
        self.rows += 1;
        for size in sizes {
            self.bytes = self.bytes.saturating_add(size? + 8);
        }
        if self.rows > self.limits.rows {
            return Err(Error::TooLarge("rows"));
        }
        if self.bytes > self.limits.bytes {
            return Err(Error::TooLarge("bytes"));
        }
        Ok(())
    }
}

/// The body of a backend's `batch`: binds, runs, reads and checks each
/// statement, then commits. `$begin` opens the transaction, `$bind` adds one
/// parameter, `$size` gives the length of one column and `$value` reads it.
macro_rules! run_batch {
    ($pool:ident, $ns:ident, $statements:ident, $limits:ident, $kind:expr, $persistent:expr,
     $begin:expr, $bind:ident, $size:ident, $value:ident) => {{
        use futures_util::TryStreamExt as _;
        use sqlx::{Column as _, Either, Executor as _, Row as _};

        let mut tx = $begin.await?;
        let mut budget = $crate::backend::Budget {
            limits: $limits,
            rows: 0,
            bytes: 0,
        };
        let mut outputs = Vec::with_capacity($statements.len());
        for (index, statement) in $statements.into_iter().enumerate() {
            let sql = $crate::rewrite::rewrite(&statement.sql, $ns, $kind)?;
            let mut query = sqlx::query(sqlx::AssertSqlSafe(sql)).persistent($persistent);
            for param in statement.params {
                query = $bind(query, param);
            }
            let mut output = orewyn_shared::world::db::Output::default();
            {
                let mut stream = (&mut *tx).fetch_many(query);
                while let Some(step) = stream.try_next().await? {
                    match step {
                        Either::Left(done) => output.affected += done.rows_affected(),
                        Either::Right(row) => {
                            if output.columns.is_empty() {
                                let names = row.columns().iter().map(|c| c.name().to_owned());
                                output.columns = names.collect();
                            }
                            budget.add((0..row.len()).map(|i| $size(&row, i)))?;
                            let values =
                                (0..row.len())
                                    .map(|i| $value(&row, i))
                                    .collect::<Result<Vec<_>, _>>()?;
                            output.rows.push(values);
                        }
                    }
                }
            }
            if let Some(expected) = statement.expect
                && expected != output.affected
            {
                let changed = output.affected;
                return Err(Error::Expected {
                    index,
                    expected,
                    changed,
                });
            }
            outputs.push(output);
        }
        tx.commit().await?;
        Ok(outputs)
    }};
}
use run_batch;
