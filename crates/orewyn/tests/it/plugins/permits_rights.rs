//! The rights of operators are permissions: a plugin gives each to a player who is no operator,
//! and takes it from one who is.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::commands::replies::reply;
use crate::common::answers::{answered, until_client, up_to_now};
use crate::common::beds::stand;
use crate::common::building::{HOTBAR, item, providers, state_of, world};
use crate::common::clock::count_ticks;
use crate::common::lists::Lists;
use crate::common::plugins::{self, Dir};
use crate::common::worlds::message;
use crate::plugins::permits::said;

/// An instance with the plugin that sets permissions, Ann as an operator and Bob beside her.
async fn start(name: &str, keys: &str) -> (Lists, Dir, Instance, TestClient, TestClient) {
    let lists = Lists::new(name);
    let spam = "command-spam-threshold-seconds = 1000\n";
    let toml = format!(
        "{}{spam}{keys}{}",
        lists.toml(),
        world("creative", 0.5, None)
    );
    let packages =
        crate::common::packages::packages_of(&["orewyn_test_permits", "orewyn_test_clients"]);
    let dir = scene::add(crate::common::clients::only_in(packages, "test:commands"));
    let config = plugins::config(&dir, &toml);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let ann = stand(&instance, "Ann", 0.5).await;
    let bob = stand(&instance, "Bob", 1.5).await;
    (lists, dir, instance, ann, bob)
}

/// Allows `names` to Bob and denies them to Ann.
async fn swap(ann: &mut TestClient, names: &str) {
    let done = format!("set {names}");
    said(ann, &format!("permit Bob {names}"), &done).await;
    said(ann, &format!("forbid Ann {names}"), &done).await;
}

/// Whether the client can place a block of `name` beside the spawn point, at `x`.
async fn places(
    instance: &Instance,
    client: &mut TestClient,
    name: &str,
    x: i32,
    sequence: i32,
) -> bool {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    let ground = [x, 62, 0];
    client
        .use_item_on(ground, BlockFace::Up, sequence)
        .await
        .unwrap();
    // The answer comes after the block is handled, and what the tick shows before the next.
    answered(client, "msg Bob placed").await;
    up_to_now(instance, client).await;
    client.block_at(x, 63, 0) == state_of(name)
}

#[tokio::test]
async fn selectors_need_their_permission() {
    let (_lists, _dir, instance, mut ann, mut bob) = start("right-selector", "").await;
    let refused = [message("Selector not allowed")];
    assert_eq!(reply(&mut bob, "msg @s hi").await, refused);
    assert_ne!(reply(&mut ann, "msg @s hi").await, refused);

    swap(&mut ann, "orewyn:selector").await;
    assert_ne!(reply(&mut bob, "msg @s hi").await, refused);
    assert_eq!(reply(&mut ann, "msg @s hi").await, refused);
    instance.shutdown().await;
}

#[tokio::test]
async fn game_master_blocks_need_their_permission() {
    let keys = "spawn-protection = 0\n";
    let (_lists, _dir, instance, mut ann, mut bob) = start("right-blocks", keys).await;
    assert!(!places(&instance, &mut bob, "command_block", 2, 1).await);
    swap(&mut ann, "orewyn:game-master-blocks").await;
    assert!(places(&instance, &mut bob, "command_block", 2, 2).await);
    assert!(!places(&instance, &mut ann, "jigsaw", 3, 1).await);
    instance.shutdown().await;
}

/// A client opens the screens of the game master blocks from level 2, so a holder of their
/// permission is told that level. Nobody else is.
#[tokio::test]
async fn a_holder_of_game_master_blocks_is_told_level_2() {
    let (_lists, _dir, instance, mut ann, mut bob) = start("right-level", "").await;
    let blocks = "orewyn:game-master-blocks";
    let allowed = format!("set {blocks}");
    until_client(&mut bob, |c| c.operator_level() == Some(0)).await;
    said(&mut ann, &format!("permit Bob {blocks}"), &allowed).await;
    until_client(&mut bob, |c| c.operator_level() == Some(2)).await;

    said(&mut bob, "level", "level 0").await;
    let stashed = [message("stashed 3 coal")];
    assert_ne!(reply(&mut bob, "stash coal 3").await, stashed);
    said(&mut ann, &format!("forbid Bob {blocks}"), &allowed).await;
    until_client(&mut bob, |c| c.operator_level() == Some(0)).await;

    for word in ["permit", "forbid"] {
        said(&mut ann, &format!("{word} Ann {blocks}"), &allowed).await;
        assert_eq!(ann.operator_level(), Some(4), "{word}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn building_at_the_spawn_needs_its_permission() {
    let keys = "spawn-protection = 3\n";
    let (_lists, _dir, instance, mut ann, mut bob) = start("right-spawn", keys).await;
    assert!(!places(&instance, &mut bob, "glass", 2, 1).await);
    swap(&mut ann, "orewyn:spawn-protection.bypass").await;
    assert!(places(&instance, &mut bob, "glass", 2, 2).await);
    assert!(!places(&instance, &mut ann, "glass", 3, 1).await);
    instance.shutdown().await;
}

/// Whether `listener` hears that the command of `speaker` changed something.
async fn hears(instance: &Instance, speaker: &mut TestClient, listener: &mut TestClient) -> bool {
    answered(speaker, "announce").await;
    let got = up_to_now(instance, listener).await;
    got.iter()
        .any(|s| matches!(s, Seen::Message(t) if t.contains(": Announced]")))
}

#[tokio::test]
async fn hearing_commands_needs_its_permission() {
    let (_lists, _dir, instance, mut ann, mut bob) = start("right-hear", "").await;
    assert!(!hears(&instance, &mut ann, &mut bob).await);
    swap(&mut ann, "orewyn:notify.commands").await;
    assert!(hears(&instance, &mut ann, &mut bob).await);
    assert!(!hears(&instance, &mut bob, &mut ann).await);
    instance.shutdown().await;
}
