//! Locks, reads the history and applies the plan, per database.

use std::time::Duration;

use orewyn_shared::world::db::Migration;
use sqlx::{AssertSqlSafe, Connection, MySqlConnection, PgConnection, Row as _, SqliteConnection};

use super::plan::{Applied, Step, plan};
use crate::plugin::host::db::backend::{Abandon, Pool, deadline};
use crate::plugin::host::db::error::Error;
use crate::plugin::host::db::namespace::Namespace;
use crate::plugin::host::db::rewrite::rewrite;
use crate::plugin::host::db::url::Kind;

/// The history table, inside the plugin's namespace: it goes where the
/// plugin's tables go.
const HISTORY: &str = "orewyn_migrations";

/// The name of the lock that every instance takes before it migrates.
const LOCK: &str = "orewyn_migrations";

/// Applies the new migrations of `plugin` and returns how many.
///
/// The connection leaves the pool and closes at the end, so the lock cannot
/// outlive the call, however it ends.
pub(crate) async fn migrate(
    pool: &Pool,
    ns: &Namespace,
    plugin: &str,
    migrations: &[Migration],
    time: Duration,
) -> Result<u64, Error> {
    let table = ns.table(HISTORY)?;
    let run = Run {
        ns,
        plugin,
        migrations,
        table,
    };
    match pool {
        Pool::Sqlite(p) => {
            let mut conn = p.acquire().await?.detach();
            deadline(&mut conn, time).await?;
            let done = run.sqlite(&mut conn).await;
            conn.close().await?;
            done
        }
        Pool::MySql(p, _) => {
            let mut conn = p.acquire().await?.detach();
            let abandon = Abandon::watch(&mut conn, p.connect_options(), time).await?;
            let done = run.mysql(&mut conn).await;
            abandon.disarm();
            conn.close().await?;
            done
        }
        Pool::Postgres(p, _) => {
            let mut conn = p.acquire().await?.detach();
            // The server goes on with a statement that the host gave up on.
            let ms = format!("SET statement_timeout = {}", time.as_millis());
            sqlx::raw_sql(AssertSqlSafe(ms)).execute(&mut conn).await?;
            let done = run.postgres(&mut conn).await;
            conn.close().await?;
            done
        }
    }
}

struct Run<'a> {
    ns: &'a Namespace,
    plugin: &'a str,
    migrations: &'a [Migration],
    table: String,
}

impl Run<'_> {
    fn create(&self) -> String {
        format!(
            "CREATE TABLE IF NOT EXISTS {} (plugin VARCHAR(190) NOT NULL, version BIGINT NOT NULL, \
             name VARCHAR(190) NOT NULL, checksum CHAR(64) NOT NULL, done INTEGER NOT NULL, \
             PRIMARY KEY (plugin, version))",
            self.table
        )
    }
}

/// The body of one database's run. `$p1` to `$p4` are its parameter marks.
macro_rules! history {
    ($run:ident, $conn:ident, $marks:expr) => {{
        let [p1, ..] = $marks;
        let sql = format!(
            "SELECT version, checksum, done FROM {} WHERE plugin = {p1}",
            $run.table
        );
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind($run.plugin)
            .fetch_all(&mut *$conn)
            .await?;
        rows.iter()
            .map(|r| {
                Ok(Applied {
                    version: r.try_get_unchecked(0)?,
                    checksum: r.try_get_unchecked(1)?,
                    done: r.try_get_unchecked::<i64, _>(2)? != 0,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?
    }};
}

macro_rules! record {
    ($run:ident, $conn:expr, $step:ident, $done:expr, $marks:expr) => {{
        let [p1, p2, p3, p4] = $marks;
        let sql = format!(
            "INSERT INTO {} (plugin, version, name, checksum, done) VALUES ({p1}, {p2}, {p3}, {p4}, {})",
            $run.table, $done
        );
        sqlx::query(AssertSqlSafe(sql))
            .bind($run.plugin)
            .bind($step.version)
            .bind($step.name)
            .bind($step.checksum.as_str())
            .execute($conn)
            .await?;
    }};
}

const QUESTION: [&str; 4] = ["?"; 4];
const DOLLAR: [&str; 4] = ["$1", "$2", "$3", "$4"];

fn script(run: &Run<'_>, step: &Step<'_>, kind: Kind) -> Result<AssertSqlSafe<String>, Error> {
    // `?` is not a parameter in a migration: only the table names change.
    let kind = if kind == Kind::Postgres {
        Kind::MySql
    } else {
        kind
    };
    Ok(AssertSqlSafe(rewrite(step.sql, run.ns, kind)?))
}

impl Run<'_> {
    /// One write transaction holds the lock and every new migration.
    async fn sqlite(&self, conn: &mut SqliteConnection) -> Result<u64, Error> {
        let mut tx = conn.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::raw_sql(AssertSqlSafe(self.create()))
            .execute(&mut *tx)
            .await?;
        let applied = {
            let conn = &mut *tx;
            history!(self, conn, QUESTION)
        };
        let mut count = 0;
        for step in plan(self.migrations, &applied, Kind::Sqlite)? {
            sqlx::raw_sql(script(self, &step, Kind::Sqlite)?)
                .execute(&mut *tx)
                .await?;
            record!(self, &mut *tx, step, 1, QUESTION);
            count += 1;
        }
        tx.commit().await?;
        Ok(count)
    }

    /// A schema change commits on its own, so a row marks it as running first.
    async fn mysql(&self, conn: &mut MySqlConnection) -> Result<u64, Error> {
        let locked: Option<i64> = sqlx::query_scalar("SELECT GET_LOCK(?, 60)")
            .bind(LOCK)
            .fetch_one(&mut *conn)
            .await?;
        if locked != Some(1) {
            return Err(Error::Migration(
                "another instance holds the migration lock".to_owned(),
            ));
        }
        sqlx::raw_sql(AssertSqlSafe(self.create()))
            .execute(&mut *conn)
            .await?;
        let applied = history!(self, conn, QUESTION);
        let mut count = 0;
        for step in plan(self.migrations, &applied, Kind::MySql)? {
            record!(self, &mut *conn, step, 0, QUESTION);
            sqlx::raw_sql(script(self, &step, Kind::MySql)?)
                .execute(&mut *conn)
                .await?;
            let sql = format!(
                "UPDATE {} SET done = 1 WHERE plugin = ? AND version = ?",
                self.table
            );
            sqlx::query(AssertSqlSafe(sql))
                .bind(self.plugin)
                .bind(step.version)
                .execute(&mut *conn)
                .await?;
            count += 1;
        }
        Ok(count)
    }

    /// Each migration and its history row commit together.
    async fn postgres(&self, conn: &mut PgConnection) -> Result<u64, Error> {
        sqlx::query("SELECT pg_advisory_lock(hashtext($1))")
            .bind(LOCK)
            .execute(&mut *conn)
            .await?;
        sqlx::raw_sql(AssertSqlSafe(self.create()))
            .execute(&mut *conn)
            .await?;
        let applied = history!(self, conn, DOLLAR);
        let mut count = 0;
        for step in plan(self.migrations, &applied, Kind::Postgres)? {
            let mut tx = conn.begin().await?;
            sqlx::raw_sql(script(self, &step, Kind::Postgres)?)
                .execute(&mut *tx)
                .await?;
            record!(self, &mut *tx, step, 1, DOLLAR);
            tx.commit().await?;
            count += 1;
        }
        Ok(count)
    }
}
