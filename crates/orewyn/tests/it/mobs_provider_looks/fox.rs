//! The poses that the plugin has a fox take, and the food that it uses up.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use super::{started, value};
use crate::common::building::item;
use crate::common::worlds::{no_others_for, others_until};
use crate::mobs_hurt::{next, spawned};

/// The index of a fox's flags and of the main hand.
const FOX_FLAGS: u8 = 19;
const MAIN_HAND: u8 = 0;

/// Puts the item, alone, into the hand of Ann.
fn hand(instance: &orewyn::instance::Instance, name: &str) {
    scene::clear(instance, "Ann");
    scene::stack(instance, "Ann", name);
}

/// Reads on until the fox shows exactly these flags.
async fn flags(ann: &mut TestClient, fox: i32, bits: i8) {
    next(ann, move |s| {
        matches!(
            value(s, fox, FOX_FLAGS),
            Some(EntityDataValue::Byte { value }) if *value == bits
        )
    })
    .await;
}

/// What `seen` says last that the fox holds: the outer `None` for not told of yet.
#[allow(clippy::option_option, reason = "not told of is not an empty hand")]
fn held(seen: &[Other], fox: i32) -> Option<Option<i32>> {
    seen.iter().rev().find_map(|o| match o {
        Other::Equipped { id, slots } if *id == fox => {
            slots.iter().find(|(s, _)| *s == MAIN_HAND).map(|(_, i)| *i)
        }
        _ => None,
    })
}

#[tokio::test]
async fn a_fox_takes_each_pose_and_uses_up_its_berries_one_by_one() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(
        &instance,
        "fox",
        [0.5, 63.0, 2.5],
        "{equipment:{mainhand:{id:\"minecraft:sweet_berries\",count:2}}}",
    );
    let berries = Some(Some(item("sweet_berries")));
    let seen = others_until(&mut ann, |got| {
        spawned(got, "fox")
            .first()
            .is_some_and(|f| held(got, *f) == berries)
    })
    .await;
    let fox = spawned(&seen, "fox")[0];

    // Crouching, interested, pouncing and faceplanted, one at a time.
    for (name, bits) in [
        ("stick", 0x04),
        ("apple", 0x08),
        ("slime_ball", 0x10),
        ("snowball", 0x40),
    ] {
        hand(&instance, name);
        flags(&mut ann, fox, bits).await;
    }

    // One of the two goes, so the hand still holds berries.
    hand(&instance, "bowl");
    let emptied = |o: &Other| held(std::slice::from_ref(o), fox) == Some(None);
    no_others_for(&mut ann, 1_000, emptied).await;
    // The mind has seen the bowl go once the fox crouches again.
    hand(&instance, "stick");
    flags(&mut ann, fox, 0x04).await;
    hand(&instance, "bowl");
    others_until(&mut ann, |got| held(got, fox) == Some(None)).await;
    instance.shutdown().await;
}
