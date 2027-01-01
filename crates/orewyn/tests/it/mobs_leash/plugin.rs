//! A plugin ties the leash of a mob to another mob and to a boat, and takes it off, in its
//! own name and in a player's. A leash that a mob holds is still there after a restart.

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::linked;
use crate::common::building::{HOTBAR, item, joined};
use crate::common::clock::InGame;
use crate::common::plugins;
use crate::common::scene;
use crate::common::worlds::messages_until;
use crate::mobs_hurt::{next, spawned};

/// A creative world with the plugins that tie leashes and hear of them.
fn world(storage: Option<&Path>) -> (plugins::Dir, String) {
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_entities",
        "orewyn_test_entity_acts",
    ])
    .toggle("test:entity-acts-stop", false);
    let dir = scene::add(dir);
    let storage = storage.map_or_else(String::new, |p| {
        format!("storage = \"vanilla:anvil\"\npath = {:?}\n", p.display())
    });
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n{storage}"
    );
    (dir, config)
}

/// Two cows with the tags `a` and `b`, the first on Ann's lead.
async fn cows(instance: &Instance, ann: &mut TestClient) -> (i32, i32) {
    scene::summon(instance, "cow", [1.5, 63.0, 0.5], "{Tags:[\"a\"]}");
    let seen = next(ann, |s| !spawned(s, "cow").is_empty()).await;
    let a = spawned(&seen, "cow")[0];
    let still = "{Tags:[\"b\"],NoAI:1b}";
    scene::summon(instance, "cow", [-0.5, 63.0, 0.5], still);
    let seen = next(ann, |s| !spawned(s, "cow").is_empty()).await;
    let b = spawned(&seen, "cow")[0];
    ann.set_creative_slot(HOTBAR, item("lead")).await.unwrap();
    ann.use_entity(a, InteractionHand::MainHand).await.unwrap();
    next(ann, |s| linked(s, a).is_some_and(|h| h != 0)).await;
    (a, b)
}

#[tokio::test]
async fn a_plugin_ties_a_leash_to_a_cow_and_to_a_boat_and_takes_it_off() {
    let (dir, config) = world(None);
    let instance = plugins::start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    let (a, b) = cows(&instance, &mut ann).await;

    // In Ann's name, so the plugins are asked and hear of it.
    let mut bob = joined(&instance, "Bob").await;
    instance.command("tie-for Ann @e[tag=a] @e[tag=b]");
    next(&mut bob, |s| linked(s, a) == Some(b)).await;
    let said = messages_until(&mut ann, "leash entity", Duration::from_secs(10)).await;
    assert_eq!(
        said.last().map(String::as_str),
        Some("leash entity"),
        "{said:?}"
    );

    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (0.0, 45.0), 1)
        .await
        .unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "oak_boat").is_empty()).await;
    let boat = spawned(&seen, "oak_boat")[0];
    instance.command("tie @e[tag=a] @e[type=oak_boat]");
    next(&mut ann, |s| linked(s, a) == Some(boat)).await;

    instance.command("any untie @e[tag=a]");
    next(&mut ann, |s: &[Other]| linked(s, a) == Some(0)).await;
    instance.shutdown().await;
}

/// One cow is shown on the leash of the other.
fn held_again(seen: &[Other]) -> bool {
    let cows = spawned(seen, "cow");
    let holds = |&c: &i32| linked(seen, c).is_some_and(|h| h != c && cows.contains(&h));
    cows.iter().any(holds)
}

#[tokio::test]
async fn a_cow_that_a_cow_holds_is_still_held_after_a_restart() {
    let kept = tempfile::tempdir().unwrap();
    let (dir, config) = world(Some(&kept.path().join("world")));
    let instance = plugins::start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    let (a, b) = cows(&instance, &mut ann).await;
    instance.command("tie @e[tag=a] @e[tag=b]");
    next(&mut ann, |s| linked(s, a) == Some(b)).await;
    instance.shutdown().await;

    let instance = plugins::start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    // Away and back, so that the cows are shown anew.
    scene::teleport(&instance, "Ann", [1000.5, 63.0, 0.5]);
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    next(&mut ann, held_again).await;
    instance.shutdown().await;
}
