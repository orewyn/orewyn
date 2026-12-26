//! What a database server sends costs the host no more than a fixed size
//! (CWE-789). The server here announces a huge message and sends none of it,
//! so a driver that waits for it has reserved memory for it.

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::plugin::host::db::{Database, Limits, Namespace, Request};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::runtime::Handle;

use super::databases::{ask, statement};

/// The error of a query on a server that answers each connection with `reply`.
async fn error_of(scheme: &str, query: &str, reply: &'static [u8]) -> String {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    let url = format!("{scheme}://user@127.0.0.1:{port}/db?{query}");
    tokio::spawn(async move {
        while let Ok((mut client, _)) = server.accept().await {
            // PostgreSQL speaks first; MySQL waits for the greeting.
            let _ = client.write_all(reply).await;
            let _ = client.read(&mut [0; 1024]).await;
        }
    });
    let database = Database::new(url, Limits::default(), Handle::current()).unwrap();
    let plugin = database.queue("t:messages".to_owned(), Namespace::default());
    let request = Request::Batch(vec![statement("SELECT 1", vec![])]);
    ask(&plugin, request).await.unwrap_err()
}

#[tokio::test(flavor = "multi_thread")]
async fn mysql_refuses_a_huge_packet() {
    let error = error_of("mysql", "ssl-mode=disabled", &[0xff, 0xff, 0xff, 0]).await;
    assert!(error.contains("over the limit"), "{error}");
}

#[tokio::test(flavor = "multi_thread")]
async fn postgres_refuses_a_huge_message() {
    let header = &[b'R', 0x7f, 0xff, 0xff, 0xff];
    let error = error_of("postgres", "sslmode=disable", header).await;
    assert!(error.contains("over the limit"), "{error}");
}

/// A real row over the limit is refused, the next request has a new
/// connection, and a row within the budget arrives.
async fn a_row_over_the_limit(url: String) {
    let limits = Limits {
        connections: 1,
        ..Limits::default()
    };
    let database = Database::new(url.clone(), limits, Handle::current()).unwrap();
    let plugin = database.queue("t:messages".to_owned(), Namespace::default());
    let query = |sql| Request::Batch(vec![statement(sql, vec![])]);
    let error = ask(&plugin, query("SELECT repeat('x', 8000000)")).await;
    let error = error.unwrap_err();
    assert!(error.contains("over the limit"), "{url}: {error}");
    let reply = ask(&plugin, query("SELECT repeat('x', 3000000)")).await;
    assert_eq!(reply.unwrap()[0].rows.len(), 1, "{url}");
}

/// Runs when `OREWYN_TEST_MYSQL` holds a URL, as in `databases`.
#[tokio::test(flavor = "multi_thread")]
async fn mysql_refuses_a_row_over_the_limit() {
    if let Ok(url) = std::env::var("OREWYN_TEST_MYSQL") {
        a_row_over_the_limit(url).await;
    }
}

/// Runs when `OREWYN_TEST_POSTGRES` holds a URL, as in `databases`.
#[tokio::test(flavor = "multi_thread")]
async fn postgres_refuses_a_row_over_the_limit() {
    if let Ok(url) = std::env::var("OREWYN_TEST_POSTGRES") {
        a_row_over_the_limit(url).await;
    }
}
