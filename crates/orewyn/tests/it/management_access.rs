//! Who may connect to the management protocol, with what, and over what.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use serde_json::Value;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpSocket, TcpStream};

use crate::common;
use crate::management::{start, table};
use common::management::{SECRET, connect, open};

const ORIGIN: &str = "http://ok.example";

async fn refusal(addr: SocketAddr, headers: &[(&'static str, &str)]) -> (u16, String) {
    let stream = TcpStream::connect(addr).await.unwrap();
    let Err((status, body)) = open(stream, headers).await else {
        panic!("{headers:?} was let in");
    };
    let body: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["error"], "Unauthorized");
    (status, body["message"].as_str().unwrap().to_owned())
}

#[tokio::test]
async fn only_the_secret_opens_the_door() {
    let allowed = format!("allowed-origins = [\"{ORIGIN}\"]\n");
    let (instance, addr) = start(&table(&allowed)).await;
    let bearer = format!("Bearer {SECRET}");
    let browser = format!("minecraft-v1,{SECRET}");
    let wrong = "Bearer 0000000000000000000000000000000000000000";

    // As vanilla: the origin of a bearer client is not looked at.
    let stream = TcpStream::connect(addr).await.unwrap();
    let bad_origin = [("authorization", bearer.as_str()), ("origin", "http://bad")];
    assert!(open(stream, &bad_origin).await.is_ok());

    let stream = TcpStream::connect(addr).await.unwrap();
    let headers = [
        ("sec-websocket-protocol", browser.as_str()),
        ("origin", ORIGIN),
    ];
    let (_, protocol) = open(stream, &headers)
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(protocol.as_deref(), Some("minecraft-v1"));

    let missing = (401, "Missing API key".to_owned());
    assert_eq!(refusal(addr, &[]).await, missing);
    let origin = (401, "Origin Not Allowed".to_owned());
    let key = ("sec-websocket-protocol", browser.as_str());
    assert_eq!(refusal(addr, &[key]).await, origin);
    assert_eq!(
        refusal(addr, &[key, ("origin", "http://bad")]).await,
        origin
    );
    let invalid = (401, "Invalid API key".to_owned());
    assert_eq!(refusal(addr, &[("authorization", wrong)]).await, invalid);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_empty_list_of_origins_lets_no_browser_in() {
    let (instance, addr) = start(&table("")).await;
    let browser = format!("minecraft-v1,{SECRET}");
    let headers = [
        ("sec-websocket-protocol", browser.as_str()),
        ("origin", ORIGIN),
    ];
    assert_eq!(refusal(addr, &headers).await.1, "Origin Not Allowed");
    connect(addr).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn five_wrong_secrets_lock_the_address_out() {
    let (instance, addr) = start(&table("")).await;
    let wrong = [("authorization", "Bearer nope")];
    for _ in 0..5 {
        assert_eq!(refusal(addr, &wrong).await.0, 401);
    }
    // The right secret is refused too: the connection is closed at once.
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut byte = [0; 1];
    let read = tokio::io::AsyncReadExt::read(&mut stream, &mut byte);
    assert!(matches!(read.await, Ok(0) | Err(_)));
    instance.shutdown().await;
}

#[tokio::test]
async fn tls_uses_the_certificate_of_the_config() {
    let dir = tempfile::tempdir().unwrap();
    let made = rcgen::generate_simple_self_signed(vec!["localhost".to_owned()]).unwrap();
    let (cert, key) = (dir.path().join("cert.pem"), dir.path().join("key.pem"));
    std::fs::write(&cert, made.cert.pem()).unwrap();
    std::fs::write(&key, made.signing_key.serialize_pem()).unwrap();
    let secret = dir.path().join("secret");
    std::fs::write(&secret, format!("{SECRET}\n")).unwrap();
    let (instance, addr) = start(&format!(
        "[management]\nenabled = true\nport = 0\nsecret-file = {secret:?}\n\
         tls-certificate = {cert:?}\ntls-key = {key:?}\n"
    ))
    .await;

    let mut roots = rustls::RootCertStore::empty();
    roots.add(made.cert.der().clone()).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let tls = tokio_rustls::TlsConnector::from(Arc::new(config));
    let name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let stream = TcpStream::connect(addr).await.unwrap();
    let stream = tls.connect(name, stream).await.unwrap();
    let bearer = format!("Bearer {SECRET}");
    let (mut client, _) = open(stream, &[("authorization", &bearer)])
        .await
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        client.call("server/status").await["result"]["started"],
        true
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_missing_secret_stops_the_start_and_says_what_to_set() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n\
         [management]\nenabled = true\nport = 0\ntls = false\n"
    );
    let config = Config::from_toml(&text).unwrap();
    let error = Instance::start(&config).await.err().expect("no secret");
    let error = format!("{error:#}");
    assert!(error.contains("management.secret-file"), "{error}");
}

/// A connection from another loopback address than the clients of `connect`.
async fn from_another_address(addr: SocketAddr) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket
        .bind((Ipv4Addr::new(127, 0, 0, 2), 0).into())
        .unwrap();
    socket.connect(addr).await.unwrap()
}

/// Whether the instance closes the connection within `wait`.
async fn closes(stream: &mut TcpStream, wait: Duration) -> bool {
    let read = tokio::time::timeout(wait, stream.read(&mut [0; 1])).await;
    matches!(read, Ok(Ok(0) | Err(_)))
}

#[tokio::test]
async fn one_address_has_only_a_share_of_the_pending_places() {
    const SHARE: usize = 8;
    let soon = Duration::from_secs(5);
    let (instance, addr) = start(&table("")).await;
    // A handshake that succeeds gives its place back: more than a share of
    // clients of one address connect.
    let mut clients = Vec::new();
    for _ in 0..=SHARE {
        clients.push(connect(addr).await);
    }
    // So does a refused one.
    for _ in 0..=SHARE {
        let mut stream = from_another_address(addr).await;
        stream.write_all(b"not HTTP\r\n\r\n").await.unwrap();
        assert!(closes(&mut stream, soon).await);
    }
    let mut silent = Vec::new();
    for _ in 0..SHARE {
        silent.push(from_another_address(addr).await);
    }
    let mut over = from_another_address(addr).await;
    assert!(closes(&mut over, soon).await, "over the share");
    let mut other = connect(addr).await;
    assert_eq!(other.call("server/status").await["result"]["started"], true);
    // And so does one that runs out of time.
    for stream in &mut silent {
        assert!(closes(stream, Duration::from_secs(20)).await);
    }
    let mut again = from_another_address(addr).await;
    assert!(!closes(&mut again, Duration::from_secs(1)).await);
    instance.shutdown().await;
}
