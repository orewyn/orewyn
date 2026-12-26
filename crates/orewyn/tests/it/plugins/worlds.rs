//! Worlds, the one copy of each plugin and what a client sees of them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, stage, world};

use common::worlds::{BOTH_WORLDS, TWO_WORLDS, join, message, next_seen, respawn, seen};
use orewyn::tools::testclient::KeptAlive;
use std::time::Duration;

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);

#[tokio::test]
async fn with_no_worlds_table_the_client_joins_orewyn_world_as_in_0_0_2() {
    let instance = common::start("online-mode = false\n").await;
    let (_client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:world");
    assert_eq!(joined.position, (0.5, 64.0, 0.5));
    instance.shutdown().await;
}

#[tokio::test]
async fn worlds_from_the_config_give_the_default_world_and_its_spawn() {
    let instance = common::start(&format!("online-mode = false\n{TWO_WORLDS}")).await;
    let (_client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:lobby");
    assert_eq!(joined.position, (0.5, 64.0, 0.5));
    instance.shutdown().await;
}

/// A player moves from the lobby to the arena: the respawn sequence, and the connection stays.
#[tokio::test]
async fn a_plugin_moves_a_player_and_the_client_sees_the_respawn() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[world("test:world-mover-arena", "extension", "")],
    )]);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:lobby");
    let first = next_seen(&mut client).await;
    assert_eq!(first, respawn("orewyn:arena", ARENA));
    let kept = client
        .keep_alive_for(Duration::from_millis(600), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(n) if n >= 3), "{kept:?}");
    instance.shutdown().await;
}

/// One copy of the counter serves both worlds, and keeps the count of each. Three players
/// join the lobby; the second moves to the arena.
#[tokio::test]
async fn a_plugin_that_keeps_state_for_two_worlds_keeps_each_worlds_own() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-counter", "extension", ""),
            world("test:world-mover2-arena", "extension", ""),
        ],
    )])
    .set("test:world-counter", BOTH_WORLDS);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let mut all = Vec::new();
    let mut clients = Vec::new();
    for name in ["Ann", "Bob", "Cat"] {
        let (mut c, _) = join(&instance, name).await;
        all.push(seen(&mut c, 700).await);
        clients.push(c);
    }
    instance.shutdown().await;
    assert_eq!(all[0], [message("1 players have entered orewyn:lobby")]);
    assert_eq!(
        all[1],
        [
            message("2 players have entered orewyn:lobby"),
            respawn("orewyn:arena", ARENA),
            message("1 players have entered orewyn:arena"),
        ]
    );
    assert_eq!(all[2], [message("3 players have entered orewyn:lobby")]);
}

#[tokio::test]
async fn an_instance_plugin_reads_the_world_of_every_player() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world(
                "test:world-sampler",
                "extension",
                "[queries.players]\nread = [\"host:player/world\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"sample\"]",
            ),
            world("test:world-mover2-arena", "extension", ""),
        ],
    )])
    .set("test:world-sampler", BOTH_WORLDS);
    // Without the names that the instance itself puts in the sample.
    let toml = format!("hide-online-players = true\n{TWO_WORLDS}");
    let instance = plugins::start(&dir, &toml).await;
    let mut clients = Vec::new();
    for name in ["Ann", "Bob", "Cat"] {
        clients.push(join(&instance, name).await.0);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let mut c = orewyn::tools::testclient::TestClient::connect(instance.local_addr())
        .await
        .unwrap();
    let status = c.status().await.unwrap();
    let names: Vec<&str> = status["players"]["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["orewyn:arena: 1", "orewyn:lobby: 2"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_match_maker_puts_two_players_in_a_temporary_world_that_unloads_when_both_leave() {
    common::logs::capture();
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-matchmaker", "extension", ""),
            world("test:world-counter", "extension", ""),
        ],
    )])
    .set(
        "test:world-counter",
        "worlds = [\"orewyn:lobby\", \"test:match-*\"]",
    )
    .set(
        "test:world-matchmaker",
        "worlds = [\"orewyn:lobby\", \"test:match-*\"]",
    );
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let spawn = (0.5, 64.0, 0.5);
    let a = seen(&mut ann, 1200).await;
    let b = seen(&mut bob, 1200).await;
    assert!(a.contains(&respawn("test:match-1", spawn)), "{a:?} {b:?}");
    assert!(b.contains(&respawn("test:match-1", spawn)), "{b:?}");
    let in_match = |s: &[orewyn::tools::testclient::Seen]| {
        s.iter().any(|m| matches!(m, orewyn::tools::testclient::Seen::Message(t) if t.ends_with("have entered test:match-1")))
    };
    assert!(
        in_match(&a) && in_match(&b),
        "the plugin counts in the match world: {a:?} {b:?}"
    );
    drop(ann);
    drop(bob);
    for _ in 0..40 {
        if common::logs::has_line(&["world unloaded", "test:match-1"]) {
            instance.shutdown().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the match world did not unload");
}
