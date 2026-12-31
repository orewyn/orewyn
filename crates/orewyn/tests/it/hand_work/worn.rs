//! What a player takes off a mob that wears it: the block of a sulfur cube and the poppy of a copper
//! golem, with shears.

use orewyn::tools::testclient::Other;

use crate::common;
use common::building::item;
use common::farm::{Used, farm_with, has};
use common::mobs::dropped;

/// The equipment slot of a body.
const BODY: u8 = 6;
const PLANKS: &str = "{Size:1,equipment:{body:{id:\"minecraft:oak_planks\",count:1}}}";
const POPPY: &str = "{equipment:{saddle:{id:\"minecraft:poppy\",count:1}}}";

fn bared(used: &Used, mob: i32, slot: u8) -> bool {
    used.got.iter().any(|o| {
        matches!(o, Other::Equipped { id, slots } if *id == mob && slots.contains(&(slot, None)))
    })
}

#[tokio::test]
async fn shears_take_the_block_of_a_sulfur_cube_once() {
    let mut farm = farm_with("sulfur_cube", PLANKS, "shears", "survival").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("oak_planks")], "{used:?}");
    assert!(bared(&used, farm.mob, BODY), "{used:?}");
    let eject = "Neutral minecraft:entity.sulfur_cube.eject";
    assert!(has(&used.heard, eject), "{used:?}");

    let used = farm.click().await;
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_take_the_poppy_of_a_copper_golem_once() {
    let mut farm = farm_with("copper_golem", POPPY, "shears", "survival").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("poppy")], "{used:?}");
    let shear = "Player minecraft:entity.copper_golem.shear";
    assert!(has(&used.heard, shear), "{used:?}");

    let used = farm.click().await;
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    farm.instance.shutdown().await;
}
