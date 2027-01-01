//! A stream of water carries a dropped item, as vanilla's `ItemEntity.tick`.

use crate::common::scene;
use crate::common::scene::start;
use orewyn::tools::testclient::Other;

use crate::common::building::{joined, world};
use crate::common::worlds::{entity_kind, others, others_until};

/// Whether an item entity was seen beyond x = 7.
fn carried(got: &[Other]) -> bool {
    let item = entity_kind("item");
    let spawned = got.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == item => Some(*id),
        _ => None,
    });
    got.iter().any(|o| {
        matches!(o, Other::Moved { id, position, .. } if Some(*id) == spawned && position.0 > 7.0)
    })
}

#[tokio::test]
async fn a_stream_carries_a_dropped_item() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Out of reach of the item, so that she does not pick it up.
    ann.move_to(0.5, 63.0, 5.5).await.unwrap();
    // Water that runs from x = 0 towards +x between two walls.
    scene::fill(&instance, [-1, 63, -2], [9, 63, 2], "glass");
    scene::fill(&instance, [0, 63, -1], [8, 63, 1], "air");
    scene::fill(&instance, [0, 63, -1], [0, 63, 1], "water");
    // Seven blocks on, at five ticks each.
    others(&mut ann, 2500).await;
    scene::block(&instance, [2, 64, 0], "dirt");
    // The scene is set after its tick, and the command that breaks it must come later.
    others(&mut ann, 500).await;
    // Without the stream the pop of a new drop leaves it short of x = 6.
    instance.command("setblock 2 64 0 air destroy");
    let got = others_until(&mut ann, carried).await;
    assert!(carried(&got), "{got:?}");
    instance.shutdown().await;
}
