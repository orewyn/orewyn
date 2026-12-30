//! Signed chat of a player of a proxy, who moves between game instances: the
//! proxy verifies it, and each instance starts afresh.

use orewyn::tools::testclient::{ChatKind, StubSessionService};

use super::messages::{WAIT, cluster_with};
use super::switch::switch;
use crate::chat::signed::{ANN, BOB, enter, line, lines, online, start_session};
use crate::common;
use common::lists::Lists;
use common::worlds::seen;

#[tokio::test(flavor = "multi_thread")]
async fn signed_chat_verifies_after_a_move_to_another_game_instance_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let stub = StubSessionService::start().await.unwrap();
    let ops = Lists::new("chat-signed-switch");
    ops.write(
        "ops.json",
        &format!(r#"[{{"uuid":"{ANN}","name":"Ann","level":4}}]"#),
    );
    let extra = format!("online-mode = false\n{}", ops.toml());
    let (games, proxy) = cluster_with(
        dir.path(),
        &[&extra, &extra],
        &format!("{}{}", ops.toml(), online(&stub)),
    )
    .await;
    let mut clients = Vec::new();
    for who in [("Ann", ANN), ("Bob", BOB)] {
        let (mut client, _) = enter(proxy.local_addr(), &stub, who).await;
        assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
        start_session(&mut client, &stub, who.1).await;
        seen(&mut client, 500).await;
        client.take_chat();
        clients.push(client);
    }
    let [mut ann, mut bob] = <[_; 2]>::try_from(clients).ok().unwrap();
    let said = |text: &str| [line(ChatKind::Signed, &format!("<Ann> {text}"), Some(ANN))];
    ann.say("here").await.unwrap();
    assert_eq!(lines(&mut bob, 1).await, said("here"));
    assert_eq!(lines(&mut ann, 1).await, said("here"));

    switch(&mut ann, "instance game-2").await;
    seen(&mut ann, 800).await;
    ann.take_chat();
    ann.say("away").await.unwrap();
    assert_eq!(lines(&mut ann, 1).await, said("away"));

    switch(&mut ann, "instance game-1").await;
    seen(&mut ann, 800).await;
    ann.take_chat();
    ann.say("back").await.unwrap();
    assert_eq!(lines(&mut ann, 1).await, said("back"));
    assert_eq!(lines(&mut bob, 1).await.last(), said("back").first());

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
