//! Worlds, the one copy of each plugin and what a client sees of them.

use crate::common;
use crate::common::clock;

use common::answers::{hears_all, seen_until};
use common::movement::PATIENCE;
use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, join, message, next_seen, respawn};
use orewyn::tools::testclient::{KeptAlive, Seen, TestClient};
use std::time::Duration;

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);

/// [`TWO_WORLDS`] with longer to answer a keep-alive, for a test in which a client is not
/// read while it waits for something else.
fn unread() -> String {
    TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000")
}

/// Asks for the server list until its sample names `want`.
async fn sampled(address: std::net::SocketAddr, want: &[&str]) {
    let deadline = clock::now() + PATIENCE;
    loop {
        let mut client = TestClient::connect(address).await.unwrap();
        let status = client.status().await.unwrap();
        let sample = status["players"]["sample"].as_array();
        let names: Vec<&str> = sample
            .into_iter()
            .flatten()
            .map(|e| e["name"].as_str().unwrap())
            .collect();
        if names == want {
            return;
        }
        assert!(clock::now() < deadline, "{names:?}");
        clock::sleep(Duration::from_millis(50)).await;
    }
}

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
    let dir = stage(&[("orewyn_test_worlds", &[world("test:world-mover-arena", "")])]);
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
            world("test:world-counter", ""),
            world("test:world-mover2-arena", ""),
        ],
    )]);
    let instance = plugins::start(&dir, &unread()).await;
    let entered = |n: u8, world: &str| message(&format!("{n} players have entered {world}"));
    let joins = [
        ("Ann", vec![entered(1, "orewyn:lobby")]),
        (
            "Bob",
            vec![
                entered(2, "orewyn:lobby"),
                respawn("orewyn:arena", ARENA),
                entered(1, "orewyn:arena"),
            ],
        ),
        ("Cat", vec![entered(3, "orewyn:lobby")]),
    ];
    let mut clients = Vec::new();
    for (name, want) in joins {
        let (mut c, _) = join(&instance, name).await;
        hears_all(&mut c, &want).await;
        clients.push(c);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn an_instance_plugin_reads_the_world_of_every_player() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world(
                "test:world-sampler",
                "[events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/world\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"sample\"]",
            ),
            world("test:world-mover2-arena", ""),
        ],
    )]);
    // Without the names that the instance itself puts in the sample.
    let toml = format!("hide-online-players = true\n{}", unread());
    let instance = plugins::start(&dir, &toml).await;
    let mut clients = Vec::new();
    for name in ["Ann", "Bob", "Cat"] {
        clients.push(join(&instance, name).await.0);
    }
    let want = ["orewyn:arena: 1", "orewyn:lobby: 2"];
    sampled(instance.local_addr(), &want).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_match_maker_puts_two_players_in_a_temporary_world_that_unloads_when_both_leave() {
    common::logs::capture();
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-matchmaker", ""),
            world("test:world-counter", ""),
        ],
    )]);
    let instance = plugins::start(&dir, &unread()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let moved = respawn("test:match-1", (0.5, 64.0, 0.5));
    // The plugin counts in the match world.
    let in_match = |s: &[Seen]| {
        s.contains(&moved)
            && s.iter()
                .any(|m| matches!(m, Seen::Message(t) if t.ends_with("have entered test:match-1")))
    };
    seen_until(&mut ann, in_match).await;
    seen_until(&mut bob, in_match).await;
    drop(ann);
    drop(bob);
    let deadline = clock::now() + PATIENCE;
    while !common::logs::has_line(&["world unloaded", "test:match-1"]) {
        assert!(clock::now() < deadline, "the match world did not unload");
        clock::sleep(Duration::from_millis(100)).await;
    }
    instance.shutdown().await;
}
