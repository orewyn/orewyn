//! The example lobby plugin: a greeting for each world, and a match world
//! for two players.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::plugins;
use common::templates::make_template;
use common::worlds::{TWO_WORLDS, join, seen};
use loam_testclient::Seen;

#[tokio::test]
async fn the_lobby_greets_each_world_and_two_players_get_a_match_world() {
    let tmp = tempfile::tempdir().unwrap();
    let arena = tmp.path().join("arena");
    make_template(&arena).await;
    let dir = plugins::example_of("loam_example_lobby")
        .set(
            "example:lobby",
            "scope = \"world\"\nworlds = [\"loam:lobby\", \"example:match-*\"]",
        )
        .set(
            "example:matches",
            "worlds = [\"loam:lobby\", \"example:match-*\"]\n\
             settings = { template = \"example:arena\" }",
        );
    let extra = format!(
        "{TWO_WORLDS}\n[templates.\"example:arena\"]\nstorage = \"vanilla:anvil\"\npath = '{}'\n",
        arena.display()
    );
    // The arena is a saved world, so the instance needs the block data.
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.dimension, "loam:lobby");
    let first = seen(&mut ann, 600).await;
    assert_eq!(
        first,
        [Seen::Message(
            "Welcome to loam:lobby. 1 players here.".into()
        )]
    );
    let (mut bob, _) = join(&instance, "Bob").await;
    let a = seen(&mut ann, 1200).await;
    let b = seen(&mut bob, 1200).await;
    for (who, got) in [("Ann", &a), ("Bob", &b)] {
        let moved = got.iter().any(
            |s| matches!(s, Seen::Respawn { dimension, .. } if dimension == "example:match-1"),
        );
        assert!(moved, "{who}: {got:?}");
        let greeted = got
            .iter()
            .any(|s| matches!(s, Seen::Message(t) if t.starts_with("Welcome to example:match-1.")));
        assert!(greeted, "{who}: {got:?}");
    }
    // The match world shows the arena's ground, not void.
    let stone = common::flat::registry().state_id("minecraft:stone", &[]);
    assert!(
        ann.wait_for_chunks(25, Duration::from_secs(20))
            .await
            .unwrap()
    );
    assert_eq!(ann.block_at(1, 10, 1), stone);
    instance.shutdown().await;
}
