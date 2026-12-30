//! `host:http`: a plugin answers requests that the instance takes for it.

use crate::common::clock;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use crate::common::movement::PATIENCE;
use crate::common::{self, logs, plugins};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpSocket, TcpStream};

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
    logs::capture();
    let dir = plugins::package_of("orewyn_test_http");
    let instance = plugins::start(&dir, "[http]\nenabled = true\nport = 0\n").await;
    let address = instance.http_addr().unwrap();
    // `/later` is answered in a later tick, when the next request arrives.
    let later = tokio::spawn(async move { send(address, &post("later")).await });
    let deadline = clock::now() + PATIENCE;
    while !logs::has_line(&["holds a request"]) {
        assert!(clock::now() < deadline, "{:#?}", logs::lines());
        clock::sleep(Duration::from_millis(10)).await;
    }
    // Time in which an answer that was not held would arrive.
    clock::ticks_pass(&instance, 10).await;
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

/// `count` connections that say nothing.
async fn silent(address: SocketAddr, count: usize) -> Vec<TcpStream> {
    let mut held = Vec::new();
    for _ in 0..count {
        held.push(TcpStream::connect(address).await.unwrap());
    }
    held
}

/// Whether the next connection of this address is closed.
async fn refused(address: SocketAddr) -> bool {
    let mut over = TcpStream::connect(address).await.unwrap();
    let read = tokio::time::timeout(Duration::from_secs(5), over.read(&mut [0; 1])).await;
    matches!(read, Ok(Ok(0) | Err(_)))
}

#[tokio::test]
async fn one_address_has_only_a_share_of_the_http_places() {
    for (key, share) in [("", 16), ("max-connections-per-address = 1\n", 1)] {
        let http = format!("[http]\nenabled = true\nport = 0\n{key}");
        let instance = common::start(&format!("online-mode = false\n{http}")).await;
        let address = instance.http_addr().unwrap();
        let held = silent(address, share).await;
        assert!(refused(address).await, "one over the share of {share}");
        let socket = TcpSocket::new_v4().unwrap();
        socket
            .bind((Ipv4Addr::new(127, 0, 0, 2), 0).into())
            .unwrap();
        let mut other = socket.connect(address).await.unwrap();
        other
            .write_all(b"GET /none HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .await
            .unwrap();
        let mut answer = String::new();
        other.read_to_string(&mut answer).await.unwrap();
        assert!(answer.starts_with("HTTP/1.1 "), "{answer}");
        drop(held);
        instance.shutdown().await;
    }
}
