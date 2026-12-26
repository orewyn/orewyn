//! What one database answer can cost the host (CWE-789, CWE-400).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::Duration;

use orewyn::plugin::host::db::{Database, Limits, Namespace, Queue, Request};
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
    let limits = Limits {
        connections: 1,
        timeout: Duration::from_secs(2),
        ..Limits::default()
    };
    let database = Database::new(url, limits, Handle::current()).unwrap();
    let plugin = database.queue("t:limits".to_owned(), Namespace::default());

    // SQLite itself refuses the value, before it holds it.
    refused(&plugin, "SELECT zeroblob(999999999)", "too big").await;
    refused(&plugin, "SELECT length(randomblob(999999999))", "too big").await;
    // Each value fits, the row does not.
    let row = "SELECT zeroblob(3000000), zeroblob(3000000)";
    refused(&plugin, row, "over the limit of bytes").await;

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
    let limits = Limits {
        connections: 1,
        timeout: Duration::from_secs(2),
        ..Limits::default()
    };
    let database = Database::new(url, limits, Handle::current()).unwrap();
    let plugin = database.queue("t:limits".to_owned(), Namespace::default());
    refused(&plugin, ENDLESS, "").await;
    ask(&plugin, query("SELECT 1")).await.unwrap();
}
