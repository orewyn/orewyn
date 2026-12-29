//! What a database server sends costs the host no more than a fixed size
//! (CWE-789). The servers here announce a huge message, so a driver that takes
//! it reserves memory for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use orewyn::plugin::host::db::{Database, Limits, Namespace, Request};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::runtime::Handle;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs;

use super::databases::{ask, statement};

/// The first bytes of a message of 2 GiB of a `PostgreSQL` server.
const HUGE: &[u8] = &[b'R', 0x7f, 0xff, 0xff, 0xff];

async fn listen() -> (TcpListener, u16) {
    let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = server.local_addr().unwrap().port();
    (server, port)
}

/// The host refuses what the server of `url` sends.
async fn refused(url: String) {
    let database = Database::new(url, Limits::default(), Handle::current()).unwrap();
    let plugin = database.queue("t:messages".to_owned(), Namespace::default());
    let request = Request::Batch(vec![statement("SELECT 1", vec![])]);
    let error = ask(&plugin, request).await.unwrap_err();
    assert!(error.contains("over the limit"), "{error}");
}

/// A packet has at most 16 MiB, and a longer one more parts. The host stops
/// reading long before the first one ends.
#[tokio::test(flavor = "multi_thread")]
async fn mysql_refuses_an_endless_packet() {
    const PACKET: usize = 0xff_ffff;
    let (server, port) = listen().await;
    let sent = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&sent);
    tokio::spawn(async move {
        let (mut client, _) = server.accept().await.unwrap();
        client.write_all(&[0xff, 0xff, 0xff, 0]).await.unwrap();
        while count.load(Ordering::Relaxed) < 10 * PACKET {
            if client.write_all(&[0; 4096]).await.is_err() {
                break;
            }
            count.fetch_add(4096, Ordering::Relaxed);
        }
    });
    refused(format!(
        "mysql://user@127.0.0.1:{port}/db?ssl-mode=disabled"
    ))
    .await;
    let sent = sent.load(Ordering::Relaxed);
    assert!(sent < 2 * PACKET, "the server sent {sent} bytes");
}

/// The rest never comes: the length alone is enough to refuse. `hostaddr` is
/// where to connect, and the host only a name.
#[tokio::test(flavor = "multi_thread")]
async fn postgres_refuses_a_huge_message() {
    let (server, port) = listen().await;
    tokio::spawn(async move {
        let (mut client, _) = server.accept().await.unwrap();
        client.write_all(HUGE).await.unwrap();
        while client.read(&mut [0; 1024]).await.is_ok_and(|n| n > 0) {}
    });
    let query = "sslmode=disable&hostaddr=127.0.0.1";
    refused(format!("postgres://user@db.invalid:{port}/db?{query}")).await;
}

/// The limit reads the length inside TLS too, where the driver would fill all
/// that it reserves.
#[tokio::test(flavor = "multi_thread")]
async fn postgres_refuses_a_huge_message_over_tls() {
    let own = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
    let key = own.signing_key.serialize_der().try_into().unwrap();
    let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![own.cert.der().clone()], key)
        .unwrap();
    let (server, port) = listen().await;
    tokio::spawn(async move {
        let (mut client, _) = server.accept().await.unwrap();
        client.read_exact(&mut [0; 8]).await.unwrap();
        client.write_all(b"S").await.unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let mut client = acceptor.accept(client).await.unwrap();
        client.write_all(HUGE).await.unwrap();
        client.flush().await.unwrap();
        while client.read(&mut [0; 1024]).await.is_ok_and(|n| n > 0) {}
    });
    refused(format!(
        "postgres://user@127.0.0.1:{port}/db?sslmode=require"
    ))
    .await;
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
