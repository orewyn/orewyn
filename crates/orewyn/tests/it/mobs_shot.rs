//! Arrows, tridents, snowballs and explosions on farm animals (issue #1181).

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::common::building::joined;
use crate::common::mobs::removed;
use crate::common::scene::{self, start};
use crate::common::scene_fight;
use crate::mobs_hurt::{config, next, spawned, until};

/// Towards positive x and down at the body of the cow, three blocks away.
const AT_THE_COW: (f32, f32) = (-90.0, 12.0);

/// Ann with `held` in her hand, and a cow three blocks to the east.
async fn range(held: &str) -> (Instance, TestClient, i32) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::give(&instance, "Ann", held, 1);
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // `NoAI` holds the cow in the line of fire. One that wanders up to Ann lets a shot pass
    // over its back.
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    (instance, ann, cow)
}

#[tokio::test]
async fn arrows_kill_a_cow_which_drops_what_it_has() {
    hurry();
    let (instance, mut ann, cow) = range("bow").await;
    scene::give(&instance, "Ann", "arrow", 8);
    scene_fight::done(&instance, &mut ann).await;
    let mut seen = Vec::new();
    // A full draw does 6 to 11 of its 10 health.
    for _ in 0..4 {
        if seen.contains(&Other::Signalled(cow, 3)) {
            break;
        }
        shoot(&mut ann, AT_THE_COW, 1100).await;
        seen.extend(ann.others_in(Duration::from_secs(3)).await.unwrap());
    }
    until(&mut ann, &mut seen, |s| {
        s.contains(&Other::Damaged(cow))
            && s.contains(&Other::Signalled(cow, 3))
            && removed(s, cow)
            && !spawned(s, "item").is_empty()
            && !spawned(s, "experience_orb").is_empty()
    })
    .await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(seen.contains(&Other::Signalled(cow, 3)), "{seen:#?}");
    assert!(removed(&seen, cow), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_hurts_a_cow() {
    let (instance, mut ann, cow) = range("snowball").await;
    ann.use_item(InteractionHand::MainHand, AT_THE_COW, 1)
        .await
        .unwrap();
    next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_thrown_trident_hurts_a_cow() {
    let (instance, mut ann, cow) = range("trident").await;
    shoot(&mut ann, AT_THE_COW, 700).await;
    next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_explosion_kills_a_cow_that_stands_by_it() {
    let (instance, mut ann, cow) = range("stick").await;
    // Out of reach of the blast, and near enough to watch it.
    scene::teleport(&instance, "Ann", [12.5, 63.0, 0.5]);
    scene::block(&instance, [3, 63, 2], "tnt");
    scene::block(&instance, [3, 63, 3], "redstone_block");
    let seen = next(&mut ann, |s| removed(s, cow)).await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    // No player lit it, so there is no experience.
    assert!(spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}
