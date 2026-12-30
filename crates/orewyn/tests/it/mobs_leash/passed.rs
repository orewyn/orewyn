//! A sneaking player passes what they lead on to a mob or a boat, which then holds it, also
//! after a restart. A boat that a happy ghast holds hangs from it.

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::{config, lead, linked, ranch};
use crate::common::building::{HOTBAR, item, joined, rejoined};
use crate::common::plugins;
use crate::mobs_hurt::{next, spawned};

async fn click(client: &mut TestClient, entity: i32) {
    client
        .use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
}

/// Puts a boat on the ground, looking to `yaw` and down, and gives its ID.
async fn boat(ann: &mut TestClient, yaw: f32) -> i32 {
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (yaw, 45.0), 1)
        .await
        .unwrap();
    let seen = next(ann, |s| !spawned(s, "oak_boat").is_empty()).await;
    spawned(&seen, "oak_boat")[0]
}

/// Summons an entity of `kind` with `data` at `at`, and gives its ID.
async fn summon(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    kind: &str,
    at: &str,
    data: &str,
) -> i32 {
    instance.command(&format!("summon {kind} {at} {data}"));
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    spawned(&seen, kind)[0]
}

#[tokio::test]
async fn a_led_cow_is_passed_to_a_cow_and_to_a_boat_and_taken_back() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    let holder = lead(&mut ann, cow).await;
    let other = summon(&instance, &mut ann, "cow", "-0.5 63 0.5", "{NoAI:1b}").await;

    ann.sneak(true).await.unwrap();
    click(&mut ann, other).await;
    next(&mut ann, |s| linked(s, cow) == Some(other)).await;

    // A lead takes it from the other cow, whose lead drops.
    ann.sneak(false).await.unwrap();
    click(&mut ann, cow).await;
    next(&mut ann, |s| {
        linked(s, cow) == Some(holder) && !spawned(s, "item").is_empty()
    })
    .await;

    instance.command("gamemode creative Ann");
    let boat = boat(&mut ann, 0.0).await;
    ann.sneak(true).await.unwrap();
    click(&mut ann, boat).await;
    next(&mut ann, |s| linked(s, cow) == Some(boat)).await;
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
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&config).await;
    lead(&mut ann, cow).await;
    let other = summon(&instance, &mut ann, "cow", "-0.5 63 0.5", "{NoAI:1b}").await;
    ann.sneak(true).await.unwrap();
    click(&mut ann, other).await;
    next(&mut ann, |s| linked(s, cow) == Some(other)).await;
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    next(&mut ann, held_again).await;
    instance.shutdown().await;
}

/// Where the entity was last seen, up.
fn height(seen: &[Other], wanted: i32) -> Option<f64> {
    let of = |o: &Other| match o {
        Other::Moved { id, position, .. } if *id == wanted => Some(position.1),
        _ => None,
    };
    seen.iter().rev().find_map(of)
}

#[tokio::test]
async fn a_boat_hangs_from_a_happy_ghast() {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let world = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, world).await;
    let mut ann = joined(&instance, "Ann").await;
    // East, where the boat lands some 3 blocks away.
    let boat = boat(&mut ann, -90.0).await;
    ann.set_creative_slot(HOTBAR, item("lead")).await.unwrap();
    let ghast = summon(
        &instance,
        &mut ann,
        "happy_ghast",
        "3.5 68 0.5",
        "{NoAI:1b}",
    )
    .await;

    click(&mut ann, boat).await;
    next(&mut ann, |s| linked(s, boat).is_some()).await;
    ann.sneak(true).await.unwrap();
    click(&mut ann, ghast).await;
    // The four leashes lift it off the ground, and hold it some 6 blocks under the ghast.
    let seen = next(&mut ann, |s| {
        linked(s, boat) == Some(ghast) && height(s, boat).is_some_and(|y| y > 63.5)
    })
    .await;
    assert!(height(&seen, boat).is_some_and(|y| y < 65.0), "{seen:#?}");
    instance.shutdown().await;
}
