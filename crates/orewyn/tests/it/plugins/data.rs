//! `host:data`: what plugins store on chunks, blocks, players, entities and items is saved
//! with its owner, and only its plugin changes it unless it is shared (ADR i0800, ADR i1010,
//! ADR i1034, ADR i1140).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

mod any_entity;
mod entities;
mod items;
mod vanilla;

use std::path::Path;

use common::building::providers;
use common::inventory::Player;
use common::plugins::{self, Dir};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::net::auth::offline_uuid;

const ALL: &str = "bool int float text bytes list group";

async fn start(world: &Path) -> (Instance, Player, Dir) {
    start_as(world, "Ann").await
}

async fn start_as(world: &Path, name: &str) -> (Instance, Player, Dir) {
    start_in(world, name, "survival").await
}

async fn start_in(world: &Path, name: &str, mode: &str) -> (Instance, Player, Dir) {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_data")
        .toggle("test:data", true)
        .toggle("test:other", true);
    let text = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"{mode}\"\n\
         generator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\n\
         path = {:?}\n",
        world.display()
    );
    let config = plugins::config(&dir, &text);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let (client, _) = join(&instance, name).await;
    let mut ann = Player::new(client);
    ann.wait(500).await;
    (instance, ann, dir)
}

/// Says a word to the plugins and returns what they answer, if anything.
async fn say(ann: &mut Player, word: &str) -> String {
    ann.client.say(word).await.unwrap();
    let mut told = ann.wait(500).await;
    told.retain(|m| !m.starts_with('<') && !m.starts_with("chat.type"));
    told.join("\n")
}

fn stored(open: i64) -> String {
    format!("chunk [{ALL}] block [{ALL}] open Some({open}) shared true")
}

#[tokio::test]
async fn values_of_every_kind_stay_on_their_chunk_and_block_over_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "set").await, "");
    assert_eq!(say(&mut ann, "read").await, stored(1));
    say(&mut ann, "store").await;
    drop(ann);
    instance.shutdown().await;

    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "read").await, stored(1));
    assert_eq!(say(&mut ann, "chest").await, "1xSome(7)");
    drop(ann);
    instance.shutdown().await;
}

#[tokio::test]
async fn another_plugin_changes_only_what_is_shared() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "set").await;
    let answer = say(&mut ann, "try").await;
    let refused = |key| format!("`test:data/{key}` belongs to test:data, which does not share it");
    assert_eq!(
        answer,
        format!(
            "{} | {} | ok | Some(Text(\"Ann\"))",
            refused("int"),
            refused("open")
        )
    );
    assert_eq!(say(&mut ann, "read").await, stored(2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_that_changes_loses_its_values_and_limits_hold() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "set").await;
    assert_eq!(
        say(&mut ann, "big").await,
        "a world, chunk, block, player or entity holds at most 32768 bytes"
    );
    assert_eq!(
        say(&mut ann, "cbig").await,
        "a world, chunk, block, player or entity holds at most 32768 bytes"
    );
    assert_eq!(say(&mut ann, "far").await, "the chunk is not loaded");
    assert_eq!(say(&mut ann, "break").await, "");
    assert_eq!(
        say(&mut ann, "read").await,
        format!("chunk [{ALL}] block [] open None shared false")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn items_with_the_same_values_stack_and_others_do_not() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "items").await;
    assert_eq!(say(&mut ann, "pockets").await, "2xSome(1) 1xSome(2)");
    instance.shutdown().await;
}

fn stored_on_world(open: i64) -> String {
    format!("world [{ALL}] open Some({open})")
}

#[tokio::test]
async fn values_of_a_world_stay_over_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "world").await, "");
    assert_eq!(say(&mut ann, "globe").await, stored_on_world(1));
    drop(ann);
    instance.shutdown().await;
    assert!(
        world
            .join("dimensions/minecraft/overworld/data/orewyn/plugin_data.dat")
            .is_file()
    );

    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "globe").await, stored_on_world(1));
    drop(ann);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_world_keeps_its_values_from_other_plugins_and_has_a_limit() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "world").await;
    let refused = |key| format!("`test:data/{key}` belongs to test:data, which does not share it");
    assert_eq!(
        say(&mut ann, "meddle").await,
        format!("{} | {} | ok", refused("int"), refused("open"))
    );
    assert_eq!(say(&mut ann, "globe").await, stored_on_world(2));
    assert_eq!(
        say(&mut ann, "huge").await,
        "a world, chunk, block, player or entity holds at most 32768 bytes"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn values_on_a_player_are_read_and_written_while_it_is_away() {
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let ann_id = offline_uuid("Ann");
    let held = |open: i64| format!("player [{ALL}] open Some({open})");
    let (instance, mut ann, _dir) = start(&world).await;
    // Ann is new and has no file yet.
    assert_eq!(say(&mut ann, &format!("pset {ann_id}")).await, "");
    assert_eq!(say(&mut ann, &format!("pread {ann_id}")).await, held(1));
    drop(ann);
    instance.shutdown().await;

    let (instance, mut bob, _dir) = start_as(&world, "Bob").await;
    assert_eq!(say(&mut bob, &format!("pread {ann_id}")).await, held(1));
    let refused = |key| format!("`test:data/{key}` belongs to test:data, which does not share it");
    assert_eq!(
        say(&mut bob, &format!("ptry {ann_id}")).await,
        format!("{} | {} | ok", refused("int"), refused("open"))
    );
    assert_eq!(say(&mut bob, &format!("pread {ann_id}")).await, held(2));
    assert_eq!(
        say(&mut bob, &format!("pbig {ann_id}")).await,
        "a world, chunk, block, player or entity holds at most 32768 bytes"
    );
    let nobody = offline_uuid("Nobody");
    assert_eq!(
        say(&mut bob, &format!("pset {nobody}")).await,
        "no player with this UUID has been here"
    );
    assert_eq!(say(&mut bob, "pread Ann").await, "`Ann` is no UUID");
    // Ann comes back and leaves again: her save keeps the values.
    let (client, _) = join(&instance, "Ann").await;
    drop(client);
    bob.wait(500).await;
    assert_eq!(say(&mut bob, &format!("pread {ann_id}")).await, held(2));
    let file = world.join(format!("players/data/{ann_id}.dat"));
    std::fs::remove_file(file).unwrap();
    assert_eq!(
        say(&mut bob, &format!("pread {ann_id}")).await,
        "player [] open None"
    );
    instance.shutdown().await;
}
