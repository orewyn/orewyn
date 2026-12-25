//! Items are neither copied nor lost when a furnace is replaced or the instance stops
//! (milestone 0.2.2).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{item, joined, start, world};
use common::inventory::{Player, some};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, PlayerActionKind,
};

const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

async fn survivor(instance: &Instance, name: &str) -> Player {
    Player::new(joined(instance, name).await)
}

#[tokio::test]
async fn a_replaced_furnace_is_empty_and_a_held_stack_survives_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann furnace 2");
    instance.command("give Ann raw_iron 4");
    instance.command("give Ann coal");
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    ann.click(ann.window(), 31, 0, ContainerInput::QuickMove)
        .await;
    ann.click(ann.window(), 32, 0, ContainerInput::QuickMove)
        .await;
    ann.wait(300).await;
    ann.close().await;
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
    // The old furnace's drops lie where it stood, at the edge of Ann's reach from the
    // spawn. Ann steps up to them.
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.wait(500).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    let shown = |p: &Player, slot| p.screen().at(slot);
    assert_eq!((shown(&ann, 0), shown(&ann, 1)), (None, None));
    // The old furnace dropped the iron. Ann gets it after the pickup delay, which
    // is in ticks and so takes longer on a loaded instance.
    let iron = item("raw_iron");
    ann.until(|p| p.screen().total(iron) == 4).await;
    // Ann holds the iron on the cursor while the instance stops.
    let held = ann.screen().slots.iter().find(|s| s.1.item == iron);
    let held = i16::try_from(held.unwrap().0).unwrap();
    ann.click(ann.window(), held, 0, ContainerInput::Pickup)
        .await;
    ann.wait(300).await;
    assert_eq!(ann.screen().cursor, some("raw_iron", 4));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.wait(3_000).await;
    assert_eq!(ann.own.total(iron), 4);
    instance.shutdown().await;
}
