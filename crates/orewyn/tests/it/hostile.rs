//! Hostile clients: what a client that breaks the rules observes, and that
//! other players do not pay for it
//! ([security standards](../../../../docs/design/security.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

mod log_flood;

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::configuration::serverbound::CustomPayload;
use orewyn::tools::testclient::protocol::{Identifier, RestBytes};
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, TestClient};

async fn logged_in(instance: &orewyn::instance::Instance, name: &str) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client
}

async fn in_play(instance: &orewyn::instance::Instance, name: &str) -> TestClient {
    let mut client = logged_in(instance, name).await;
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
    client
}

#[tokio::test]
async fn a_client_that_floods_packets_is_kicked_for_spam() {
    // One packet a second, so the burst is seven packets.
    let instance = common::start("online-mode = false\nmax-packets-per-second = 1").await;
    let mut flooder = in_play(&instance, "Flood").await;
    let mut steady = in_play(&instance, "Steady").await;
    // Four packets a second against a budget of one: the budget runs out.
    // Each packet waits for the answer, so nothing is sent after the kick.
    let mut kicked = None;
    for _ in 0..60 {
        if flooder.swing().await.is_err() {
            break;
        }
        match flooder
            .keep_alive_for(Duration::from_millis(250), true)
            .await
        {
            Ok(KeptAlive::Disconnected(reason)) => {
                kicked = Some(reason);
                break;
            }
            Ok(KeptAlive::Open(_)) => {}
            Err(e) => panic!("the connection ended with no reason: {e}"),
        }
    }
    assert_eq!(kicked.as_deref(), Some("disconnect.spam"));
    // A player who keeps to the budget is not affected.
    steady.swing().await.unwrap();
    let kept = steady
        .keep_alive_for(Duration::from_millis(300), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_within_the_default_budget_stays() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance, "Busy").await;
    // Far more than a vanilla client sends in a moment, and inside the burst.
    for _ in 0..1000 {
        client.swing().await.unwrap();
    }
    let kept = client
        .keep_alive_for(Duration::from_millis(300), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
    instance.shutdown().await;
}

/// Sends a packet that the configuration state accepts and ignores.
async fn noise(client: &mut TestClient) -> bool {
    let packet = CustomPayload {
        channel: Identifier::new("orewyn:noise").unwrap(),
        data: RestBytes::new(vec![0]).unwrap(),
    };
    client.send_packet(&packet).await.is_ok()
}

#[tokio::test]
async fn a_client_that_never_finishes_configuration_is_dropped_and_frees_its_place() {
    // Each step may take 400 ms, and the whole way to play 800 ms. One player fits.
    let instance = common::start(
        "online-mode = false\nmax-players = 1\nlogin-timeout-ms = 400\npre-play-timeout-ms = 800",
    )
    .await;
    let mut staller = logged_in(&instance, "Staller").await;
    // A packet every 50 ms keeps every step inside its own timeout, so only
    // the total deadline can end this connection.
    let mut dropped = false;
    for _ in 0..100 {
        if !noise(&mut staller).await {
            dropped = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(dropped, "the connection stayed open for 5 seconds");
    // The place that the staller held is free again.
    let mut next = in_play(&instance, "Next").await;
    let kept = next
        .keep_alive_for(Duration::from_millis(200), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_login_of_a_player_ends_the_first_and_keeps_the_second() {
    // Regression: the first connection stayed open and span on its closed
    // queue, and when it ended its leave removed the second one.
    let instance = common::start("online-mode = false").await;
    let mut first = in_play(&instance, "Twin").await;
    let mut second = in_play(&instance, "Twin").await;
    let kept = first.keep_alive_for(Duration::from_secs(5), true).await;
    let Ok(KeptAlive::Disconnected(reason)) = kept else {
        panic!("the first connection was not told why it ended: {kept:?}");
    };
    assert_eq!(reason, "multiplayer.disconnect.duplicate_login");
    drop(first);
    // The second connection is the player now, also after the first is gone.
    let kept = second
        .keep_alive_for(Duration::from_millis(500), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = ping.status().await.unwrap();
    assert_eq!(status["players"]["online"], 1, "{status}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_address_that_logs_in_too_often_is_refused_before_the_session_check() {
    let instance =
        common::start("online-mode = false\nmax-logins-per-address-per-minute = 2").await;
    for name in ["One", "Two"] {
        let mut client = logged_in(&instance, name).await;
        client.configure(None).await.unwrap();
    }
    let mut third = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = third.login("Three", |_, _| {}).await.unwrap();
    let LoginOutcome::Disconnected(reason) = outcome else {
        panic!("the third login in a minute went through: {outcome:?}");
    };
    assert!(reason.to_string().contains("too often"), "{reason}");
    // A server list ping is not a login and still gets its answer.
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    assert_eq!(ping.status().await.unwrap()["players"]["max"], 20);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_frame_too_long_for_the_handshake_is_refused_by_its_length() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    // The login timeout is long, so only the frame limit can end this soon.
    let instance = common::start("online-mode = false\nlogin-timeout-ms = 20000").await;
    let mut socket = tokio::net::TcpStream::connect(instance.local_addr())
        .await
        .unwrap();
    // The length prefix of a frame of 100,000 bytes, and nothing after it.
    socket.write_all(&[0xa0, 0x8d, 0x06]).await.unwrap();
    let mut rest = Vec::new();
    let closed = tokio::time::timeout(Duration::from_secs(5), socket.read_to_end(&mut rest)).await;
    assert!(
        closed.is_ok(),
        "the instance waited for a frame that no packet before login can fill"
    );
    // A player still gets through configuration, whose packets are longer.
    in_play(&instance, "Fine").await;
    instance.shutdown().await;
}
