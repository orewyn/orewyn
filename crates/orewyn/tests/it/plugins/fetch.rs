//! `host:http/send`: a plugin sends requests to the hosts that the config lists for it
//! (`cargo xtask plugins` builds the plugin).

use crate::common::clock;
use crate::common::clock::{count_ticks, hurry};
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::config::Hosts;
use orewyn::instance::Instance;
use orewyn::instance::replay::run as replay;
use orewyn::kernel::replay::{MemorySink, RecordingRequest, read};
use orewyn::tools::testclient::TestClient;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::common;
use common::lists::run;
use common::plugins::{config, patient};
use common::worlds::{join, message, seen};

fn answer(status: &str, extra: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

async fn serve(mut stream: TcpStream) {
    let mut got = Vec::new();
    let mut buffer = [0; 4096];
    // The requests are small: the head, and for a `POST` the body `hi`.
    while !(got.ends_with(b"\r\n\r\n") || got.ends_with(b"\r\n\r\nhi")) {
        match stream.read(&mut buffer).await {
            Ok(n) if n > 0 => got.extend_from_slice(&buffer[..n]),
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&got);
    let path = request.split(' ').nth(1).unwrap_or_default();
    let response = match path {
        "/echo" => {
            let asked = request.contains("x-ask: yes") && request.ends_with("hi");
            answer("201 Created", "", if asked { "got hi" } else { "no" })
        }
        "/moved" => answer("307 Temporary Redirect", "Location: /echo\r\n", ""),
        "/away" => answer("302 Found", "Location: http://unlisted.invalid/\r\n", ""),
        "/big" => answer("200 OK", "", &"x".repeat(1024 * 1024 + 1)),
        "/slow" => {
            clock::sleep(Duration::from_secs(60)).await;
            return;
        }
        _ => answer("404 Not Found", "", ""),
    };
    let _ = stream.write_all(response.as_bytes()).await;
}

async fn service() -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(serve(stream));
        }
    });
    (address, task)
}

/// Runs a command and waits for the line of chat that the plugin answers with.
async fn ask(client: &mut TestClient, command: &str, answer: &str) {
    let mut all = run(client, command).await;
    let expected = message(answer);
    for _ in 0..200 {
        if all.contains(&expected) {
            return;
        }
        all.extend(seen(client, 100).await);
    }
    panic!("`{command}` was not answered with `{answer}`: {all:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_reaches_only_the_hosts_it_may_and_a_replay_sends_nothing() {
    let (address, service) = service().await;
    let port = address.port();
    let dir = common::packages::package_of("orewyn_test_fetch");
    let mut config = config(&dir, "");
    let hosts = Hosts {
        public: [format!("localhost:{port}")].into(),
        private: [address.to_string()].into(),
    };
    config.plugins.hosts.insert("test:fetch".to_owned(), hosts);
    // `toobig` moves over 1 MiB through one call, which a busy machine does not finish
    // before the hang deadline: the call traps and nobody is answered.
    patient(&mut config);
    let sink = MemorySink::new();
    let mut header = orewyn::instance::replay::header(&config);
    header.full = true;
    let recording = RecordingRequest {
        sink: Box::new(sink.writer()),
        header,
    };
    let instance = Instance::start_recorded(&config, Vec::new(), Some(recording))
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;

    let base = format!("http://{address}");
    ask(&mut ann, &format!("post {base}/echo"), "201 got hi").await;
    ask(&mut ann, &format!("post {base}/moved"), "201 got hi").await;
    ask(
        &mut ann,
        "get http://unlisted.invalid/",
        "`unlisted.invalid:80` is not a host that the config lists for this plugin",
    )
    .await;
    ask(
        &mut ann,
        &format!("get {base}/away"),
        "a redirect was refused: `unlisted.invalid:80` is not a host that the config lists \
         for this plugin",
    )
    .await;
    ask(
        &mut ann,
        &format!("get http://localhost:{port}/echo"),
        "`localhost` has a private address; list it in `permissions.private-hosts`",
    )
    .await;
    ask(
        &mut ann,
        &format!("toobig {base}/echo"),
        "the body is over 1 MiB",
    )
    .await;
    ask(
        &mut ann,
        &format!("get {base}/big"),
        "the body of the answer is over 1 MiB",
    )
    .await;
    ask(
        &mut ann,
        &format!("get {base}/slow"),
        "the server did not answer in 10 seconds",
    )
    .await;
    instance.shutdown().await;
    service.abort();

    let file = read(&sink.bytes()).unwrap();
    let outcome = tokio::task::spawn_blocking(move || replay(&config, &file, Vec::new(), true))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outcome.divergence, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_has_at_most_eight_requests_open() {
    hurry();
    let (address, service) = service().await;
    let dir = common::packages::package_of("orewyn_test_fetch");
    let mut config = config(&dir, "");
    let hosts = Hosts {
        public: std::collections::BTreeSet::default(),
        private: [address.to_string()].into(),
    };
    config.plugins.hosts.insert("test:fetch".to_owned(), hosts);
    let instance = Instance::start(&config).await.inspect(count_ticks).unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;

    // `/slow` is not answered, so each request stays open.
    for _ in 0..8 {
        run(&mut ann, &format!("get http://{address}/slow")).await;
    }
    ask(
        &mut ann,
        &format!("get http://{address}/slow"),
        "a plugin has at most 8 HTTP requests open",
    )
    .await;
    instance.shutdown().await;
    service.abort();
}
