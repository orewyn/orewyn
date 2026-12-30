//! A click that a plugin takes costs the held item what the plugin says
//! ([ADR-3421](../../../../../docs/adr/ADR-3421-a-claimed-use-answers-with-its-cost.md)).

use orewyn::protocol::generated::types::BlockFace;

use super::{AT, start_in};
use crate::common::inventory::{Player, some};
use crate::common::scene;

/// The first hotbar slot of the inventory window.
const HOTBAR_SLOT: usize = 36;

#[tokio::test]
async fn a_taken_click_wears_a_tool_shrinks_a_stack_and_empties_a_bucket() {
    let (_dir, instance, ann) = start_in("survival", "stone", "\"use\"").await;
    let mut ann = Player::new(ann);
    scene::block(&instance, AT, "minecraft:stone");
    for (item, count) in [("shears", 1), ("bone", 2), ("water_bucket", 1)] {
        scene::give(&instance, "Ann", item, count);
    }
    let [x, y, z] = AT;
    ann.until(|ann| {
        ann.own.at(HOTBAR_SLOT + 2) == some("water_bucket", 1)
            && ann.client.block_at(x, y, z) == crate::common::building::state_of("stone")
    })
    .await;
    let north = BlockFace::North;
    let worn = |ann: &Player| {
        let slot = ann.own.slots.iter().find(|(slot, _)| *slot == HOTBAR_SLOT);
        slot.map(|s| s.1.damage)
    };

    ann.client.use_item_on(AT, north, 1).await.unwrap();
    ann.until(|ann| worn(ann) == Some(1)).await;

    ann.client.select_slot(1).await.unwrap();
    ann.client.use_item_on_at(AT, north, 0.25, 2).await.unwrap();
    ann.stays(300, |ann| ann.own.at(HOTBAR_SLOT + 1) == some("bone", 2))
        .await;
    ann.client.use_item_on(AT, north, 3).await.unwrap();
    ann.until(|ann| ann.own.at(HOTBAR_SLOT + 1) == some("bone", 1))
        .await;

    ann.client.select_slot(2).await.unwrap();
    ann.client.use_item_on(AT, north, 4).await.unwrap();
    ann.until(|ann| ann.own.at(HOTBAR_SLOT + 2) == some("bucket", 1))
        .await;
    instance.shutdown().await;
}
