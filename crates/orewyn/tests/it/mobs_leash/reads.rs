//! A plugin reads who holds which leash, gives a leash other lengths and pulls what a happy
//! ghast holds with its own springs.

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::linked;
use super::plugin::{cows, world};
use crate::common::building::{HOTBAR, item, joined};
use crate::common::worlds::{messages_until, no_others_for};
use crate::common::{plugins, scene};
use crate::mobs_hurt::{next, spawned};

/// A boat where Ann looks.
async fn boat(ann: &mut TestClient) -> i32 {
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (0.0, 45.0), 1)
        .await
        .unwrap();
    let seen = next(ann, |s| !spawned(s, "oak_boat").is_empty()).await;
    spawned(&seen, "oak_boat")[0]
}

/// The height at which the entity was last seen to move to.
fn height(seen: &[Other], wanted: i32) -> Option<f64> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == wanted => Some(position.1),
        _ => None,
    })
}

#[tokio::test]
async fn a_plugin_reads_what_a_player_already_leads() {
    let (dir, config) = world(None);
    let instance = plugins::start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    // Ann ties this one by hand, before the plugin asks.
    cows(&instance, &mut ann).await;
    instance.command("leads Ann");
    let said = messages_until(&mut ann, "leads cow", Duration::from_secs(10)).await;
    assert_eq!(
        said.last().map(String::as_str),
        Some("leads cow"),
        "{said:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_leash_with_longer_lengths_neither_breaks_nor_pulls_early() {
    let (dir, config) = world(None);
    let instance = plugins::start(&scene::add(dir), &config).await;
    let mut ann = joined(&instance, "Ann").await;
    cows(&instance, &mut ann).await;
    let boat = boat(&mut ann).await;
    // The second cow is 14 blocks from the boat, beyond the 12 of a leash.
    scene::teleport(&instance, "@e[tag=b]", [0.5, 63.0, 16.5]);
    instance.command("lengths @e[type=oak_boat] @e[tag=b] 16 0");
    instance.command("tie @e[type=oak_boat] @e[tag=b]");
    next(&mut ann, |s| linked(s, boat).is_some_and(|h| h != 0)).await;
    no_others_for(&mut ann, 2000, |o| match o {
        Other::Linked { source, dest } => *source == boat && *dest == 0,
        Other::Moved { id, .. } => *id == boat,
        _ => false,
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_lifts_a_boat_that_a_happy_ghast_holds() {
    let (dir, config) = world(None);
    let instance = plugins::start(&scene::add(dir), &config).await;
    let mut ann = joined(&instance, "Ann").await;
    let boat = boat(&mut ann).await;
    scene::summon(&instance, "happy_ghast", [0.5, 75.0, 2.5], "{NoAI:1b}");
    next(&mut ann, |s| !spawned(s, "happy_ghast").is_empty()).await;
    instance.command("springs");
    instance.command("lengths @e[type=oak_boat] @e[type=happy_ghast] 16 0");
    instance.command("tie @e[type=oak_boat] @e[type=happy_ghast]");
    next(&mut ann, |s| height(s, boat).is_some_and(|y| y > 64.5)).await;
    instance.shutdown().await;
}
