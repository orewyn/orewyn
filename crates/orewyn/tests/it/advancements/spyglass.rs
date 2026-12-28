//! Looking at a parrot, a ghast and the ender dragon through a spyglass earns their
//! advancements (issue #2153).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::TestClient;

use super::{earned, saved};
use crate::common::building::{joined, start, world};
use crate::common::worlds::seen;

/// Summons `kind` to the east of the player, looks at it for a moment, and removes it.
async fn spy(
    instance: &Instance,
    ann: &mut TestClient,
    (kind, x, pitch): (&str, f64, f32),
    sequence: i32,
) {
    instance.command(&format!(
        "summon {kind} {x} 63 0.5 {{NoAI:1b,NoGravity:1b}}"
    ));
    seen(ann, 600).await;
    // East, and down by `pitch`.
    ann.look(-90.0, pitch).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, pitch), sequence)
        .await
        .unwrap();
    seen(ann, 600).await;
    ann.release_use_item(sequence + 1).await.unwrap();
    instance.command(&format!("kill @e[type={kind}]"));
    // Long enough for the dead to be gone.
    seen(ann, 1_500).await;
}

#[tokio::test]
async fn looking_at_a_mob_through_a_spyglass_earns_its_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let instance = start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann spyglass");
    seen(&mut ann, 600).await;
    spy(&instance, &mut ann, ("parrot", 4.5, 16.0), 1).await;
    // A wall hides the ghast.
    for y in 63..68 {
        instance.command(&format!("setblock 3 {y} 0 stone"));
    }
    spy(&instance, &mut ann, ("ghast", 12.5, 0.0), 3).await;
    drop(ann);
    instance.shutdown().await;

    let first = saved(&folder);
    earned(&first, "adventure/spyglass_at_parrot", "spyglass_at_parrot");
    assert!(
        first["minecraft:adventure/spyglass_at_ghast"].is_null(),
        "{first:#}"
    );

    let instance = start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("fill 3 63 0 3 67 0 air");
    instance.command("clear Ann");
    instance.command("give Ann spyglass");
    seen(&mut ann, 600).await;
    spy(&instance, &mut ann, ("ghast", 12.5, 0.0), 1).await;
    spy(&instance, &mut ann, ("ender_dragon", 30.5, 0.0), 3).await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    for name in ["parrot", "ghast", "dragon"] {
        let advancement = format!("adventure/spyglass_at_{name}");
        earned(&saved, &advancement, &format!("spyglass_at_{name}"));
    }
}
