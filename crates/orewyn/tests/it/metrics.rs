//! The metrics endpoint, through its network interface.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

mod cluster_traces;
mod collector;
mod of_plugins;
mod otlp;
mod traces;

use crate::common;

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use common::plugins;
use common::replays::{motd_plugin, traffic};
use orewyn::telemetry::metrics;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpSocket, TcpStream};

pub(crate) async fn get(addr: SocketAddr, path: &str) -> String {
    get_as(addr, path, "localhost").await
}

async fn get_as(addr: SocketAddr, path: &str, host: &str) -> String {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
    s.write_all(request.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    out
}

/// The value of the first sample line that starts with `name`.
pub(crate) fn sample(text: &str, name: &str) -> f64 {
    text.lines()
        .find_map(|l| l.strip_prefix(name)?.rsplit(' ').next()?.parse().ok())
        .unwrap_or_else(|| panic!("no sample {name} in {text}"))
}

/// The reference documents what the exporter really writes, names and all.
pub(crate) fn every_series_is_in_the_registry(answer: &str) {
    for name in answer.lines().filter_map(|l| l.strip_prefix("# TYPE ")) {
        let name = name.split(' ').next().unwrap();
        let known = metrics::ALL.iter().any(|m| m.prometheus_name() == name);
        assert!(known || name == "target_info", "{name} is not documented");
    }
}

#[tokio::test]
async fn the_endpoint_serves_the_instance_in_prometheus_text() {
    let dir = motd_plugin();
    let instance = plugins::start(&dir, "[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    assert!(addr.ip().is_loopback(), "localhost by default");
    traffic(instance.local_addr()).await;
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = player.login("Bo", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;

    let answer = get(addr, "/metrics").await;
    assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"), "{answer}");
    assert!(answer.contains("# TYPE minecraft_tick_duration_seconds histogram"));
    assert!(answer.contains("service_name=\"orewyn\""), "{answer}");
    assert!(sample(&answer, "player_count ") >= 1.0);
    assert!(sample(&answer, "minecraft_entity_count ") >= 1.0);
    assert!(sample(&answer, "minecraft_tick_duration_seconds_count ") > 1.0);
    assert!(sample(&answer, "player_login_duration_seconds_count ") >= 1.0);
    assert!(
        sample(
            &answer,
            "minecraft_network_packets_total{network_io_direction=\"receive\"}"
        ) > 1.0
    );
    assert!(
        sample(
            &answer,
            "plugin_calls_total{plugin_id=\"test:fields/motd\"}"
        ) >= 1.0
    );
    every_series_is_in_the_registry(&answer);
    // Reading does not reset: the next scrape has at least as many ticks.
    let again = get(addr, "/metrics").await;
    assert!(
        sample(&again, "minecraft_tick_duration_seconds_count ")
            >= sample(&answer, "minecraft_tick_duration_seconds_count ")
    );
    assert!(get(addr, "/").await.starts_with("HTTP/1.1 404"));
    drop(player);
    instance.shutdown().await;
}

/// A connection from `127.0.0.<host>`.
async fn from(host: u8, addr: SocketAddr) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket
        .bind((Ipv4Addr::new(127, 0, 0, host), 0).into())
        .unwrap();
    socket.connect(addr).await.unwrap()
}

#[tokio::test]
async fn one_address_has_only_a_share_of_the_metrics_places() {
    const SHARE: usize = 4;
    let instance =
        common::start("online-mode = false\n[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    // Silent connections keep their places until the request runs out of time.
    let mut held = Vec::new();
    for _ in 0..SHARE {
        held.push(from(2, addr).await);
    }
    let mut over = from(2, addr).await;
    let read = tokio::time::timeout(Duration::from_secs(2), over.read(&mut [0; 1])).await;
    assert!(
        matches!(read, Ok(Ok(0) | Err(_))),
        "over the share: {read:?}"
    );
    assert!(
        get(addr, "/metrics")
            .await
            .starts_with("HTTP/1.1 200 OK\r\n")
    );
    drop(held);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_endpoint_holds_at_most_its_places() {
    const PLACES: u8 = 16;
    const SHARE: u8 = 4;
    let instance =
        common::start("online-mode = false\n[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    // Full shares of as many addresses as it takes to fill the places.
    let mut held = Vec::new();
    for n in 0..PLACES {
        held.push(from(2 + n / SHARE, addr).await);
    }
    // From an address with no place of its own, so only the total refuses it.
    let mut over = from(2 + PLACES / SHARE, addr).await;
    let read = tokio::time::timeout(Duration::from_secs(2), over.read(&mut [0; 1])).await;
    assert!(
        matches!(read, Ok(Ok(0) | Err(_))),
        "over the total: {read:?}"
    );
    drop(held);
    instance.shutdown().await;
}

/// A web page that points its own name at 127.0.0.1 (DNS rebinding) keeps
/// that name in `Host`, so it reads nothing.
#[tokio::test]
async fn a_loopback_listener_refuses_the_host_of_another_machine() {
    let instance =
        common::start("online-mode = false\n[metrics]\nenabled = true\nport = 0\n").await;
    let addr = instance.metrics_addr().expect("metrics are on");
    let foreign = get_as(addr, "/metrics", "evil.example:9225").await;
    assert!(
        foreign.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{foreign}"
    );
    assert!(!foreign.contains("player_count"), "{foreign}");
    let by_address = get_as(addr, "/metrics", &addr.to_string()).await;
    assert!(
        by_address.starts_with("HTTP/1.1 200 OK\r\n"),
        "{by_address}"
    );
    instance.shutdown().await;
}
