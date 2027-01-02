//! Looking at a parrot, a ghast and the ender dragon through a spyglass earns their
//! advancements (issue #2153).

use crate::common::folders::vanilla_advancements;
use std::time::Duration;

use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::TestClient;

use super::Told;
use crate::common::answers::up_to_now;
use crate::common::building::{joined, world};
use crate::common::clock::InGame;
use crate::common::scene::start;

/// The yaw of each way that Ann looks, so that no mob stands in the way to another.
const EAST: f32 = -90.0;
const SOUTH: f32 = 0.0;
const WEST: f32 = 90.0;

/// Holds the spyglass up, `yaw` and `pitch` away.
async fn spy(ann: &mut TestClient, yaw: f32, pitch: f32, sequence: i32) {
    ann.look(yaw, pitch).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (yaw, pitch), sequence)
        .await
        .unwrap();
}

#[tokio::test]
async fn looking_at_a_mob_through_a_spyglass_earns_its_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut told = Told::default();
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann spyglass");
    // A wall hides the ghast.
    instance.command("fill 0 63 3 0 67 3 stone");
    for (kind, x, z) in [
        ("parrot", 4.5, 0.5),
        ("ghast", 0.5, 12.5),
        ("ender_dragon", -29.5, 0.5),
    ] {
        instance.command(&format!(
            "summon {kind} {x} 63 {z} {{NoAI:1b,NoGravity:1b}}"
        ));
    }
    up_to_now(&instance, &mut ann).await;

    spy(&mut ann, EAST, 16.0, 1).await;
    told.hear(
        &mut ann,
        "adventure/spyglass_at_parrot",
        "spyglass_at_parrot",
    )
    .await;
    ann.release_use_item(2).await.unwrap();

    spy(&mut ann, SOUTH, 0.0, 3).await;
    // Many ticks of a use that the wall leaves without a sight of the ghast.
    let end = instance.kernel_stats().ticks() + 20;
    while instance.kernel_stats().ticks() < end {
        told.take(ann.seen_in(Duration::from_millis(100)).await.unwrap());
    }
    assert!(!told.has("adventure/spyglass_at_ghast", "spyglass_at_ghast"));
    instance.command("fill 0 63 3 0 67 3 air");
    told.hear(&mut ann, "adventure/spyglass_at_ghast", "spyglass_at_ghast")
        .await;
    ann.release_use_item(4).await.unwrap();

    spy(&mut ann, WEST, 0.0, 5).await;
    told.hear(
        &mut ann,
        "adventure/spyglass_at_dragon",
        "spyglass_at_dragon",
    )
    .await;
    instance.shutdown().await;
}
