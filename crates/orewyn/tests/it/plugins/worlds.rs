//! Worlds, world copies and what a client sees of them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, stage, world};
use common::worlds::{BOTH_WORLDS, TWO_WORLDS, WORLD_SCOPE, join, message, respawn, seen};
use orewyn::tools::testclient::{KeptAlive, Seen};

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
        &[world("test:world-mover-arena", "extension", &[], "")],
    )]);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut client, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "orewyn:lobby");
    let first = client
        .next_seen(std::time::Duration::from_secs(2))
        .await
        .unwrap();
    assert_eq!(first, Some(respawn("orewyn:arena", ARENA)));
    let kept = client
        .keep_alive_for(std::time::Duration::from_millis(600), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(n) if n >= 3), "{kept:?}");
    instance.shutdown().await;
}

/// The scenario of the scope comparison: three players join the lobby, the
/// second moves to the arena. Returns what each client saw.
async fn flow(counter: &str, set: &str) -> Vec<Vec<Seen>> {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world(counter, "extension", &["world"], ""),
            world("test:world-mover2-arena", "extension", &[], ""),
        ],
    )])
    .set(counter, set);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let mut all = Vec::new();
    let mut clients = Vec::new();
    for name in ["Ann", "Bob", "Cat"] {
        let (mut c, _) = join(&instance, name).await;
        all.push(seen(&mut c, 700).await);
        clients.push(c);
    }
    instance.shutdown().await;
    all
}

#[tokio::test]
async fn one_copy_for_each_world_counts_its_own_players() {
    let all = flow("test:world-counter", WORLD_SCOPE).await;
    assert_eq!(all[0], [message("1 players have entered orewyn:lobby")]);
    assert_eq!(
        all[1],
        [
            message("2 players have entered orewyn:lobby"),
            respawn("orewyn:arena", ARENA),
            message("1 players have entered orewyn:arena"),
        ]
    );
    // The lobby copy never saw the arena entry: the third player is the third in the lobby.
    assert_eq!(all[2], [message("3 players have entered orewyn:lobby")]);
}

#[tokio::test]
async fn a_world_safe_plugin_gives_the_same_observations_at_both_scopes() {
    let at_world = flow("test:world-counter", WORLD_SCOPE).await;
    let at_instance = flow("test:world-counter", BOTH_WORLDS).await;
    assert_eq!(at_world, at_instance);
}

#[tokio::test]
async fn a_plugin_that_is_not_world_safe_is_caught_by_the_comparison() {
    let at_world = flow("test:world-leaky", WORLD_SCOPE).await;
    let at_instance = flow("test:world-leaky", BOTH_WORLDS).await;
    assert_ne!(
        at_world, at_instance,
        "the scope declaration of test:world-leaky is wrong: its counter is shared across worlds"
    );
    // At instance scope the arena entry is the third entry of one global counter.
    assert_eq!(
        at_instance[1][2],
        message("3 players have entered orewyn:arena")
    );
    assert_eq!(
        at_world[1][2],
        message("1 players have entered orewyn:arena")
    );
}

#[tokio::test]
async fn a_world_copy_reads_only_the_rows_of_its_world() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world(
                "test:world-profiles",
                "extension",
                &["world"],
                "[queries.players]\nread = [\"host:player/profile\"]",
            ),
            world("test:world-mover2-arena", "extension", &[], ""),
        ],
    )])
    .set("test:world-profiles", WORLD_SCOPE);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(seen(&mut ann, 600).await, [message("here: Ann")]);
    let (mut bob, _) = join(&instance, "Bob").await;
    assert_eq!(
        seen(&mut bob, 800).await,
        // The mover runs before the profile reader (plugin-ID order), so the move is first.
        [
            respawn("orewyn:arena", ARENA),
            message("here: Ann, Bob"),
            message("here: Bob"),
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_instance_plugin_reads_the_world_of_every_player() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world(
                "test:world-sampler",
                "extension",
                &[],
                "[queries.players]\nread = [\"host:player/world\"]\n[events.\"orewyn:status/ping\"]\nsets = [\"sample\"]",
            ),
            world("test:world-mover2-arena", "extension", &[], ""),
        ],
    )])
    .set("test:world-sampler", BOTH_WORLDS);
    // Without the names that the instance itself puts in the sample.
    let toml = format!("hide-online-players = true\n{TWO_WORLDS}");
    let instance = plugins::start(&dir, &toml).await;
    let mut clients = Vec::new();
    for name in ["Ann", "Bob", "Cat"] {
        clients.push(join(&instance, name).await.0);
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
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
