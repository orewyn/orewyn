//! Items are neither copied nor lost when a furnace is replaced or the instance stops
//! (milestone 0.2.2).

use crate::common;
use crate::common::recipes;
use crate::common::scene;
use crate::common::scene::start;

use super::{FLOOR, PLACED, survivor};
use super::{collect, place_and_open};
use common::building::{item, state_of, world};
use common::inventory::{Player, some};
use common::worlds::join;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, PlayerActionKind,
};

#[tokio::test]
async fn a_replaced_furnace_is_empty_and_a_held_stack_survives_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "furnace", 2);
    scene::give(&instance, "Ann", "raw_iron", 4);
    scene::give(&instance, "Ann", "coal", 1);
    ann.until(|p| p.own.at(36) == some("furnace", 2) && p.own.at(38) == some("coal", 1))
        .await;
    place_and_open(&mut ann).await;
    ann.click(ann.window(), 31, 0, ContainerInput::QuickMove)
        .await;
    ann.click(ann.window(), 32, 0, ContainerInput::QuickMove)
        .await;
    let iron_in = |p: &Player| p.shows(&[(0, some("raw_iron", 4)), (32, None)]);
    ann.until(iron_in).await;
    ann.close().await;
    // The furnace lights before it is broken, so that an unlit one is the new one.
    let [x, y, z] = PLACED;
    let lit = state_of("furnace[facing=north,lit=true]");
    ann.until(|p| p.client.block_at(x, y, z) == lit).await;
    // Broken and placed again at once: the new furnace holds nothing of the old one.
    ann.client
        .dig(
            PlayerActionKind::StartDestroyBlock,
            PLACED,
            BlockFace::Up,
            90,
        )
        .await
        .unwrap();
    ann.client.select_slot(0).await.unwrap();
    ann.client
        .use_item_on(FLOOR, BlockFace::Up, 91)
        .await
        .unwrap();
    let new = state_of("furnace[facing=north,lit=false]");
    ann.until(|p| p.client.block_at(x, y, z) == new).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    // A late update of the closed window can fill `open` before the new one opens.
    ann.until(|p| p.opened.is_some() && p.open.is_some()).await;
    let shown = |p: &Player, slot| p.screen().at(slot);
    assert_eq!((shown(&ann, 0), shown(&ann, 1)), (None, None));
    // The old furnace dropped the iron. Ann gets it after the pickup delay, which
    // is in ticks and so takes longer on a loaded instance.
    let iron = item("raw_iron");
    collect(&mut ann, |p| p.screen().total(iron) == 4).await;
    // Ann holds the iron on the cursor while the instance stops.
    let held = ann.screen().slots.iter().find(|s| s.1.item == iron);
    let held = i16::try_from(held.unwrap().0).unwrap();
    ann.click(ann.window(), held, 0, ContainerInput::Pickup)
        .await;
    ann.until(|p| p.screen().cursor == some("raw_iron", 4))
        .await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.until(|p| p.own.total(iron) == 4).await;
    ann.stays(3_000, |p| p.own.total(iron) == 4).await;
    instance.shutdown().await;
}
