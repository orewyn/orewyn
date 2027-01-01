//! An enderman of the plugin of a world's mobs (`test:herd`): a client sees the block that it
//! was stored with, then what the plugin has it carry and its open mouth, also after a
//! restart, and sees it let go.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{clear, started, value};
use crate::mobs_hurt::{next, spawned};

/// The indices of what an enderman carries and whether its mouth is open.
const CARRIED: u8 = 16;
const ANGRY: u8 = 17;
/// The states of stone and of a grass block without snow.
const STONE: i32 = 1;
const GRASS: i32 = 9;

fn carries(seen: &[Other], mob: i32, state: i32) -> bool {
    matches!(
        value(seen, mob, CARRIED),
        Some(EntityDataValue::OptionalBlockState { value }) if value.0 == state
    )
}

fn angry(seen: &[Other], mob: i32, open: bool) -> bool {
    matches!(
        value(seen, mob, ANGRY),
        Some(EntityDataValue::Boolean { value }) if *value == open
    )
}

#[tokio::test]
async fn a_client_sees_what_an_enderman_carries_and_its_open_mouth() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let (instance, mut ann) = started(&world).await;
    scene::summon(
        &instance,
        "enderman",
        [1.5, 63.0, 2.5],
        "{carriedBlockState:\"minecraft:stone\"}",
    );
    let seen = next(&mut ann, |s| {
        spawned(s, "enderman")
            .first()
            .is_some_and(|&mob| carries(s, mob, STONE))
    })
    .await;
    let mob = spawned(&seen, "enderman")[0];
    scene::give(&instance, "Ann", "feather", 1);
    next(&mut ann, |s| carries(s, mob, GRASS) && angry(s, mob, true)).await;

    // With no feather held, the plugin says nothing, so the looks are what was saved.
    clear(&instance, &mut ann).await;
    drop(ann);
    instance.shutdown().await;
    let (instance, mut ann) = started(&world).await;
    let seen = next(&mut ann, |s| {
        spawned(s, "enderman")
            .first()
            .is_some_and(|&mob| carries(s, mob, GRASS) && angry(s, mob, true))
    })
    .await;
    let mob = spawned(&seen, "enderman")[0];
    scene::give(&instance, "Ann", "bone", 1);
    next(&mut ann, |s| carries(s, mob, 0) && angry(s, mob, false)).await;
    instance.shutdown().await;
}
