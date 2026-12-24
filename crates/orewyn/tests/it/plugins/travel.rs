//! `host:clients`: a plugin stores a cookie, sends a player to another
//! instance, and reads the cookie there at login. And the `transfer` command.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::tools::testclient::protocol::generated::types::Intent;
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};
use serde_json::json;

#[tokio::test]
async fn a_cookie_goes_with_a_transferred_player_and_is_read_at_login() {
    let dir = only("test:traveller", "");
    let first = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&first, "Ann").await;
    let got = seen(&mut ann, 1000).await;
    let ticket = b"7 to the arena".to_vec();
    assert_eq!(
        got,
        [
            message("refused: a cookie is at most 5120 bytes, not 5121"),
            Seen::Cookie("test:ticket".into(), ticket.clone()),
            Seen::Transfer("arena.example".into(), 25_570),
        ]
    );
    first.shutdown().await;

    let accepting = format!("allow-transfers = true\n{TWO_WORLDS}");
    let second = plugins::start(&dir, &accepting).await;
    let mut ann = TestClient::connect(second.local_addr()).await.unwrap();
    ann.cookies.insert("test:ticket".into(), ticket);
    ann.handshake(Intent::Transfer).await.unwrap();
    let outcome = ann.login_after_handshake("Ann", |_, _| {}).await.unwrap();
    assert_eq!(
        outcome,
        LoginOutcome::Disconnected(json!({"text": "ticket 7 to the arena"}))
    );
    // A client without the cookie gets in.
    join(&second, "Bob").await;
    second.shutdown().await;
}

#[tokio::test]
async fn the_transfer_command_sends_the_players_it_names() {
    let instance = common::start("online-mode = false").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    seen(&mut ann, 400).await;
    seen(&mut bob, 400).await;
    // The console has no player to send.
    instance.command("transfer arena.example");
    instance.command("transfer arena.example 25570 Ann");
    let got = seen(&mut ann, 1000).await;
    assert_eq!(got, [Seen::Transfer("arena.example".into(), 25_570)]);
    assert_eq!(seen(&mut bob, 400).await, []);
    instance.shutdown().await;
}
