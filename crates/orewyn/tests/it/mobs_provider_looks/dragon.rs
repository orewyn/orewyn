//! The ender dragon that the plugin of a world's mobs (`test:herd`) flies: a client sees it
//! move and change its phase, and a hit on its head takes more of it than one on a wing.

use crate::common::scene;
use std::time::Duration;

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use super::{at, started, value};
use crate::mobs_hurt::{next, spawned};

const HEALTH: u8 = 9;
const PHASE: u8 = 16;
const CHARGING: i32 = 8;
/// The parts of a dragon by how far their client IDs are past its own.
const HEAD: i32 = 1;
const WING: i32 = 7;

fn health(seen: &[Other], mob: i32) -> Option<f32> {
    match value(seen, mob, HEALTH) {
        Some(EntityDataValue::Float { value }) => Some(*value),
        _ => None,
    }
}

/// Swings a charged iron sword at a part, and returns the health that the dragon is left with.
async fn hit(ann: &mut TestClient, dragon: i32, part: i32, above: f32) -> f32 {
    // The cooldown of the sword, and the ticks in which the dragon takes no new hit.
    ann.others_for(Duration::from_secs(2)).await.unwrap();
    ann.attack(dragon + part).await.unwrap();
    let less = |s: &[Other]| health(s, dragon).is_some_and(|h| h < above);
    health(&next(ann, less).await, dragon).unwrap()
}

#[tokio::test]
async fn a_hit_on_the_head_of_a_dragon_does_more_than_one_on_a_wing_and_it_flies() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::give(&instance, "Ann", "iron_sword", 1);
    // Its head is 6.5 blocks to the north of it, just ahead of her.
    scene::summon(&instance, "ender_dragon", [0.5, 63.0, 9.5], "");
    let seen = next(&mut ann, |s| spawned(s, "ender_dragon").len() == 1).await;
    let dragon = spawned(&seen, "ender_dragon")[0];

    let left = hit(&mut ann, dragon, HEAD, 10.0).await;
    assert!((left - 4.0).abs() < 0.01, "the head took {}", 10.0 - left);
    // Under its left or right wing.
    scene::teleport(&instance, "Ann", [5.0, 63.0, 9.5]);
    let after = hit(&mut ann, dragon, WING, left).await;
    assert!(
        (left - after - 2.5).abs() < 0.01,
        "the wing took {}",
        left - after
    );

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "feather", 1);
    let charges = |s: &[Other]| {
        let phase = value(s, dragon, PHASE);
        // Head first, so to the north, through the air where it was spawned.
        let flew = at(s, dragon).is_some_and(|p| p.2 < 6.0 && (p.1 - 63.0).abs() < 0.01);
        flew && matches!(phase, Some(EntityDataValue::Int { value }) if value.0 == CHARGING)
    };
    next(&mut ann, charges).await;
    instance.shutdown().await;
}
