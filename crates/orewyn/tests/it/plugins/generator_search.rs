//! `test:landmarks`: what a plugin generator does beyond making terrain
//! ([ADR-0558](../../../../../docs/adr/ADR-0558-plugin-generators-answer-searches.md)).

use std::time::Duration;

use orewyn::model::world_storage::WorldStorage;
use orewyn::storage::anvil::AnvilStorage;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::state;
use crate::common::movement::PATIENCE;
use crate::common::plugins;
use crate::common::worlds::{entity_kind, generated_chunks, join};
use crate::storage::anvil_helpers::{VERSION, codec, overworld, stone_chunk, upgraded};

const WORLD: &str =
    "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:landmarks\"\n";

/// The answer to a command that searches, which comes when the search is done.
async fn answer(client: &mut TestClient, line: &str) -> String {
    client.command(line).await.unwrap();
    loop {
        match client.next_seen(Duration::from_secs(20)).await.unwrap() {
            Some(Seen::Message(said)) => return said,
            Some(_) => {}
            None => return format!("no answer to {line}"),
        }
    }
}

/// Reads until the client has what `done` looks for. It gives up after [`PATIENCE`], and the
/// assertion that follows fails: a busy machine answers later than any fixed window.
async fn wait_until(client: &mut TestClient, done: impl Fn(&TestClient) -> bool) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !done(client) && tokio::time::Instant::now() < deadline {
        client.next_seen(Duration::from_millis(100)).await.unwrap();
    }
}

#[tokio::test]
async fn a_plugin_generator_is_searched_places_its_structure_and_fills_its_chunks() {
    let dir = plugins::package_of("orewyn_test_landmarks");
    // `op` writes its file, which must not be the one in the crate.
    let files = tempfile::tempdir().unwrap();
    let ops = files.path().join("ops.json");
    let instance = plugins::start(&dir, &format!("ops-file = {ops:?}\n{WORLD}")).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    // The config names no spawn point: the generator gave it, once it had loaded.
    assert_eq!(joined.position, (8.5, 63.0, 8.5));
    instance.command("op Ann");
    generated_chunks(&mut ann).await;
    let stand = entity_kind("armor_stand");
    wait_until(&mut ann, |c| {
        c.operator_level() == Some(4) && c.entities().any(|e| e.kind == stand)
    })
    .await;
    assert_eq!(ann.operator_level(), Some(4));

    assert_eq!(ann.block_at(0, 62, 0), state("stone"));
    let chest = ann.block_entity_at(8, 63, 12);
    assert!(chest.is_some(), "the chest");
    assert!(
        ann.entities().any(|e| e.kind == stand),
        "the armour stand of the chunk"
    );

    let said = answer(&mut ann, "locate structure test:tower").await;
    assert!(
        said.contains("test:tower") && said.contains("[32, ~, 48]"),
        "{said}"
    );
    let said = answer(&mut ann, "locate biome minecraft:plains").await;
    assert!(
        said.contains("minecraft:plains") && said.contains("32"),
        "{said}"
    );

    let said = answer(&mut ann, "seek test:tower").await;
    assert_eq!(said, "found test:tower 32 48");

    let said = answer(&mut ann, "place structure test:tower 4 64 4").await;
    assert!(said.contains("test:tower"), "{said}");
    let bricks = state("bricks");
    wait_until(&mut ann, |c| {
        c.block_at(4, 64, 4) == bricks && c.block_at(4, 65, 4) == bricks
    })
    .await;
    assert_eq!(ann.block_at(4, 64, 4), state("bricks"));
    assert_eq!(ann.block_at(4, 65, 4), state("bricks"));
    instance.shutdown().await;
}

/// The test generator puts its floor as low as the old terrain to its west starts.
#[tokio::test]
async fn a_plugin_generator_reads_the_old_chunk_beside_a_new_one() {
    let dir = plugins::package_of("orewyn_test_landmarks");
    let saved = tempfile::tempdir().unwrap();
    let path = saved.path().to_str().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let old = upgraded(&codec(VERSION), &stone_chunk(&codec(VERSION), -1, 0));
    storage.save("orewyn:world", &[old]).unwrap();
    drop(storage);

    let world = format!("{WORLD}storage = \"vanilla:anvil\"\npath = {path:?}\nread-only = true\n");
    let instance = plugins::start(&dir, &world).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    assert_eq!(ann.block_at(0, -64, 0), state("stone"));
    assert_eq!(ann.block_at(0, 62, 0), state("air"));
    // The chunk to the west of this one is not old.
    assert_eq!(ann.block_at(16, 62, 0), state("stone"));
    instance.shutdown().await;
}

#[tokio::test]
async fn the_spawn_point_of_a_plugin_generator_is_kept_in_the_save() {
    let dir = plugins::package_of("orewyn_test_landmarks");
    let saved = tempfile::tempdir().unwrap();
    let path = saved.path().to_str().unwrap();
    let world = format!("{WORLD}storage = \"vanilla:anvil\"\npath = {path:?}\n");
    for start in ["new", "again"] {
        let instance = plugins::start(&dir, &world).await;
        let (_ann, joined) = join(&instance, "Ann").await;
        assert_eq!(joined.position, (8.5, 63.0, 8.5), "{start}");
        instance.shutdown().await;
    }
}
