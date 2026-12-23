//! `host:http`: a plugin answers requests that the instance takes for it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::net::SocketAddr;
use std::time::Duration;

use crate::common::plugins;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

async fn send(address: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

fn post(path: &str) -> String {
    format!(
        "POST /test/http/{path}?a=1 HTTP/1.1\r\nHost: localhost\r\nX-Ask: hi\r\nContent-Length: 4\r\n\r\nbody"
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_answers_requests_below_its_own_path() {
    let dir = plugins::package_of("orewyn_test_http");
    let instance = plugins::start(&dir, "[http]\nenabled = true\nport = 0\n").await;
    let address = instance.http_addr().unwrap();
    // `/later` is answered in a later tick, when the next request arrives.
    let later = tokio::spawn(async move { send(address, &post("later")).await });
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!later.is_finished());
    let now = send(address, &post("now")).await;
    for (path, response) in [("now", now), ("later", later.await.unwrap())] {
        assert!(response.starts_with("HTTP/1.1 201"), "{response}");
        assert!(response.contains("x-answer: yes"), "{response}");
        let body = format!("POST /{path} a=1 hi\nbody");
        assert!(response.ends_with(&body), "{response}");
    }
    let unknown = send(
        address,
        "GET /test/other HTTP/1.1\r\nHost: localhost\r\n\r\n",
    )
    .await;
    assert!(unknown.starts_with("HTTP/1.1 404"), "{unknown}");
    let rebound = send(
        address,
        "GET /test/http HTTP/1.1\r\nHost: evil.example\r\n\r\n",
    )
    .await;
    assert!(rebound.starts_with("HTTP/1.1 403"), "{rebound}");
    instance.shutdown().await;
}
