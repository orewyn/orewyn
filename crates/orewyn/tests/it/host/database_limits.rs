//! What one database answer can cost the host (CWE-789, CWE-400).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::Arc;
use std::time::Duration;

use orewyn::plugin::host::db::{Database, Limits, Namespace, Queue, Request};
use orewyn_shared::world::db::{Migration, Sql, Value};
use tokio::runtime::Handle;

use super::databases::{ask, statement};

/// Never ends and never returns a row.
const ENDLESS: &str =
    "WITH RECURSIVE n(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM n) SELECT count(*) FROM n";

fn query(sql: &str) -> Request {
    Request::Batch(vec![statement(sql, vec![])])
}

async fn refused(plugin: &Queue, sql: &str, why: &str) {
    let error = ask(plugin, query(sql)).await.unwrap_err();
    assert!(error.contains(why), "{sql}: {error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn sqlite_answers_are_bounded_in_size_and_time() {
    let dir = std::env::temp_dir().join(format!("orewyn-db-limits-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let url = format!("sqlite:{}", dir.join("test.db").display());
    // One connection, so a statement that keeps it stops the next one.
    let database = Database::new(url, one_connection(), Handle::current()).unwrap();
    let plugin = database.queue("t:limits".to_owned(), Namespace::default());

    // SQLite itself refuses the value, before it holds it.
    refused(&plugin, "SELECT zeroblob(999999999)", "too big").await;
    refused(&plugin, "SELECT length(randomblob(999999999))", "too big").await;
    // Each value fits, the row does not.
    let row = "SELECT zeroblob(3000000), zeroblob(3000000)";
    refused(&plugin, row, "over the limit of bytes").await;
    // A row of many values is refused before SQLite builds any of them.
    let many = vec!["randomblob(4000000)"; 65].join(", ");
    refused(&plugin, &format!("SELECT {many}"), "too many columns").await;

    refused(&plugin, ENDLESS, "").await;
    ask(&plugin, query("SELECT 1")).await.unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// The server goes on with a statement unless it is told when to stop. Runs
/// when `OREWYN_TEST_POSTGRES` holds a URL, as in `databases`.
#[tokio::test(flavor = "multi_thread")]
async fn postgres_ends_an_endless_statement() {
    let Ok(url) = std::env::var("OREWYN_TEST_POSTGRES") else {
        return;
    };
    let database = Database::new(url, one_connection(), Handle::current()).unwrap();
    let plugin = database.queue("t:limits".to_owned(), Namespace::default());
    refused(&plugin, ENDLESS, "").await;
    ask(&plugin, query("SELECT 1")).await.unwrap();

    let running = "SELECT count(*) FROM pg_stat_activity \
                   WHERE state = 'active' AND query LIKE '%pg_sleep(600)%' \
                   AND pid <> pg_backend_pid()";
    endless_migration(&database, "SELECT pg_sleep(600)", running).await;
}

/// `MySQL` and `MariaDB`, when `OREWYN_TEST_MYSQL` holds a URL.
#[tokio::test(flavor = "multi_thread")]
async fn mysql_ends_an_endless_statement() {
    let Ok(url) = std::env::var("OREWYN_TEST_MYSQL") else {
        return;
    };
    let database = Database::new(url, one_connection(), Handle::current()).unwrap();
    let plugin = database.queue("t:limits".to_owned(), Namespace::default());
    let running = "SELECT count(*) FROM information_schema.processlist \
                   WHERE info LIKE '%SLEEP(600)%' AND id <> CONNECTION_ID()";
    // Not only a `SELECT`: `MySQL` has no time limit of its own for the rest.
    for endless in ["SELECT SLEEP(600)", "DO SLEEP(600)"] {
        refused(&plugin, endless, "did not answer").await;
        ask(&plugin, query("SELECT 1")).await.unwrap();
        gone(&plugin, running).await;
    }
    endless_migration(&database, "DO SLEEP(600)", running).await;
}

fn one_connection() -> Limits {
    Limits {
        connections: 1,
        timeout: Duration::from_secs(2),
        ..Limits::default()
    }
}

/// A migration that runs out of its time leaves nothing running on the server.
async fn endless_migration(database: &Arc<Database>, sql: &str, running: &str) {
    let namespace = Namespace::default();
    let id = format!("t:endless{}", std::process::id());
    let migrating = database.queue(id.clone(), namespace.clone());
    let migration = Migration {
        version: 1,
        name: "endless".to_owned(),
        sql: Sql {
            any: sql.to_owned(),
            ..Sql::default()
        },
    };
    ask(&migrating, Request::Migrate(vec![migration]))
        .await
        .unwrap_err();
    let other = database.queue("t:watching".to_owned(), namespace);
    gone(&other, running).await;
}

/// The server ends what the host gave up on; the kill takes a moment.
async fn gone(plugin: &Queue, running: &str) {
    for _ in 0..50 {
        let rows = ask(plugin, query(running)).await.unwrap();
        if rows[0].rows[0][0] == Value::Int(0) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the server still runs the statement");
}
