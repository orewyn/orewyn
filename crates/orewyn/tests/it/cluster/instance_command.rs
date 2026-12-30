//! `/instance` is the proxy's: it lists it, completes it and runs it, and
//! checks the operator level itself
//! ([ADR-3424](../../../../docs/adr/ADR-3424-the-proxy-provides-the-instance-command.md)).

use std::time::Duration;

use orewyn::tools::testclient::{Seen, TestClient};

use super::messages::{WAIT, cluster_with};
use super::play::join;
use super::switch::ask;
use crate::common::clock;
use crate::common::lists::{Lists, offline, told};
use crate::common::logs;
use crate::common::worlds::message;

fn listed(client: &TestClient) -> Vec<&String> {
    let tree = client.command_tree().iter();
    tree.filter(|node| node.starts_with("instance ")).collect()
}

/// The words that the client is offered for `line`.
async fn offered(client: &mut TestClient, line: &str) -> Vec<String> {
    client.complete(line).await.unwrap();
    loop {
        match client.next_seen(WAIT).await.unwrap() {
            Some(Seen::Suggestions(_, _, words)) => return words,
            Some(_) => {}
            None => panic!("no completions of `{line}`"),
        }
    }
}

/// `Ann` moves `Bob`. A game instance that just started takes no identity for
/// a few seconds, so the first tries may fail.
async fn move_bob(ann: &mut TestClient, bob: &mut TestClient) {
    let started = clock::now();
    loop {
        let asked = "Asked the proxy to move Bob to game-2";
        ask(
            ann,
            "instance game-2 bob",
            |seen| matches!(seen, Seen::Message(text) if text.contains(asked)),
        )
        .await;
        while let Some(seen) = bob.next_seen(Duration::from_secs(2)).await.unwrap() {
            if seen == Seen::Reconfigure {
                return;
            }
        }
        assert!(clock::since(started) < WAIT, "Bob was not moved");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_proxy_provides_the_instance_command() {
    logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("instance-command");
    let extra = offline(&ops, "");
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &extra], &ops.toml()).await;
    // `Ann` is an operator, `Bob` is not.
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    // An answer comes after the tree, which the client gets when it joins.
    let got = told(&mut bob, "instance game-2", "Unknown or incomplete").await;
    let unknown = message("Unknown or incomplete command: instance");
    assert!(got.contains(&unknown), "{got:?}");
    let got = told(&mut ann, "instance game-2 Nobody", "No player").await;
    assert!(got.contains(&message("No player was found")), "{got:?}");

    assert!(!listed(&ann).is_empty(), "{:?}", ann.command_tree());
    assert!(listed(&bob).is_empty(), "{:?}", listed(&bob));
    assert_eq!(offered(&mut ann, "/instance ").await, ["game-1", "game-2"]);
    assert_eq!(offered(&mut ann, "/instance game-2 B").await, ["Bob"]);
    move_bob(&mut ann, &mut bob).await;
    bob.reconfigure().await.unwrap();

    games[0].command("instance game-2 Ann");
    let started = clock::now();
    while !logs::lines()
        .iter()
        .any(|line| line.contains("The proxy has /instance"))
    {
        assert!(clock::since(started) < WAIT, "not said");
        tokio::task::yield_now().await;
    }

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}

/// The game instance lists `Ann` as an operator, which the proxy does not.
#[tokio::test(flavor = "multi_thread")]
async fn a_game_instance_cannot_raise_the_level_of_the_proxy() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("instance-level");
    let nobody = Lists::new("instance-level-nobody");
    nobody.write("ops.json", "[]");
    let extra = offline(&ops, "");
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &extra], &nobody.toml()).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;

    let got = told(&mut ann, "instance game-2", "Unknown or incomplete").await;
    let unknown = message("Unknown or incomplete command: instance");
    assert!(got.contains(&unknown), "{got:?}");
    assert!(listed(&ann).is_empty(), "{:?}", listed(&ann));

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
