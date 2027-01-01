//! Leads: a client leashes a cow, is followed by it, ties it to a fence and loses the lead
//! when the leash breaks. `plugin` has a plugin tie leashes to mobs and boats.

use crate::common::clock::InGame;
use crate::common::scene;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand, ItemStack,
};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, registry_id, rejoined, with_mobs, world};
use common::mobs::removed;
use common::worlds::no_others_for;

mod plugin;

const FENCE: [i32; 3] = [2, 63, 2];

fn linked(seen: &[Other], source: i32) -> Option<i32> {
    let of = |o: &Other| match o {
        Other::Linked { source: s, dest } if *s == source => Some(*dest),
        _ => None,
    };
    seen.iter().rev().find_map(of)
}

/// Where the entity was last seen along x.
fn x_of(seen: &[Other], wanted: i32) -> Option<f64> {
    let of = |o: &Other| match o {
        Other::Moved { id, position, .. } if *id == wanted => Some(position.0),
        _ => None,
    };
    seen.iter().rev().find_map(of)
}

/// A world with physics, whose chunks leave soon.
fn config(dir: Option<&Path>) -> String {
    with_mobs(&world("survival", 0.5, dir)).replace(
        "view-distance = 2\n",
        "view-distance = 2\nunload-delay = 10\n",
    )
}

/// Ann in survival with leads, and a cow beside her.
async fn ranch(config: &str) -> (Instance, TestClient, i32) {
    let instance = scene::start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::give(&instance, "Ann", "lead", 4);
    scene::block(&instance, FENCE, "oak_fence");
    scene::summon(&instance, "cow", [1.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    (instance, ann, cow)
}

async fn lead(ann: &mut TestClient, cow: i32) -> i32 {
    ann.use_entity(cow, InteractionHand::MainHand)
        .await
        .unwrap();
    let seen = next(ann, |s| linked(s, cow).is_some()).await;
    linked(&seen, cow).unwrap()
}

#[tokio::test]
async fn a_led_cow_follows_and_is_let_go() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    assert_ne!(lead(&mut ann, cow).await, 0);

    scene::teleport(&instance, "Ann", [8.5, 63.0, 0.5]);
    // It comes to 2 blocks of her, which is also near enough to reach it.
    next(&mut ann, |s| x_of(s, cow).is_some_and(|x| x > 6.0)).await;

    ann.use_entity(cow, InteractionHand::MainHand)
        .await
        .unwrap();
    next(&mut ann, |s| {
        linked(s, cow) == Some(0) && !spawned(s, "item").is_empty()
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_leash_pulled_too_far_breaks_and_drops_the_lead() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    lead(&mut ann, cow).await;

    scene::teleport(&instance, "Ann", [15.5, 63.0, 0.5]);
    next(&mut ann, |s| {
        linked(s, cow) == Some(0) && !spawned(s, "item").is_empty()
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_tied_to_a_fence_stays_until_the_knot_or_the_fence_goes() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;

    // A fence does nothing with a lead for one who leads nothing.
    ann.use_item_on(FENCE, BlockFace::Up, 1).await.unwrap();
    let kind = registry_id("entity_type", "leash_knot");
    let knotted = |o: &Other| matches!(o, Other::Spawned { kind: k, .. } if *k == kind);
    no_others_for(&mut ann, 1_000, knotted).await;

    let holder = lead(&mut ann, cow).await;
    ann.use_item_on(FENCE, BlockFace::Up, 2).await.unwrap();
    let seen = next(&mut ann, |s| {
        let knot = spawned(s, "leash_knot").first().copied();
        knot.is_some() && linked(s, cow) == knot
    })
    .await;
    let knot = spawned(&seen, "leash_knot")[0];
    assert_ne!(knot, holder);

    // Using the knot takes the cow back, and the empty knot goes.
    ann.use_entity(knot, InteractionHand::MainHand)
        .await
        .unwrap();
    next(&mut ann, |s| {
        linked(s, cow) == Some(holder) && removed(s, knot)
    })
    .await;

    // Breaking the knot lets the cow go.
    ann.use_item_on(FENCE, BlockFace::Up, 3).await.unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "leash_knot").is_empty()).await;
    ann.attack(spawned(&seen, "leash_knot")[0]).await.unwrap();
    next(&mut ann, |s| linked(s, cow) == Some(0)).await;

    // So does breaking its fence.
    lead(&mut ann, cow).await;
    ann.use_item_on(FENCE, BlockFace::Up, 4).await.unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "leash_knot").is_empty()).await;
    let knot = spawned(&seen, "leash_knot")[0];
    scene::block(&instance, FENCE, "air");
    // The lead that dropped before may still lie there, and the new one joins it.
    next(&mut ann, |s| {
        linked(s, cow) == Some(0)
            && removed(s, knot)
            && (!spawned(s, "item").is_empty() || stacked(s))
    })
    .await;
    instance.shutdown().await;
}

/// An item was shown to hold two leads or more.
fn stacked(seen: &[Other]) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { values, .. } => values.iter().any(|(_, value)| {
            matches!(value, EntityDataValue::ItemStack { value: ItemStack::Stack { count, .. } } if count.0 > 1)
        }),
        _ => false,
    })
}

/// The cow is shown again, on the leash of a knot that is shown again.
fn tied_again(seen: &[Other]) -> bool {
    let cow = spawned(seen, "cow").first().copied();
    let knot = spawned(seen, "leash_knot").first().copied();
    cow.zip(knot)
        .is_some_and(|(c, k)| linked(seen, c) == Some(k))
}

#[tokio::test]
async fn a_tied_cow_is_still_tied_after_its_chunk_was_unloaded_and_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&config).await;
    lead(&mut ann, cow).await;
    ann.use_item_on(FENCE, BlockFace::Up, 1).await.unwrap();
    next(&mut ann, |s| !spawned(s, "leash_knot").is_empty()).await;

    scene::teleport(&instance, "Ann", [1000.5, 63.0, 0.5]);
    next(&mut ann, |s| removed(s, cow)).await;
    // The chunk leaves memory after its delay, and nothing drops there.
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let seen = next(&mut ann, tied_again).await;
    assert!(spawned(&seen, "item").is_empty(), "{seen:#?}");
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    next(&mut ann, tied_again).await;
    instance.shutdown().await;
}
