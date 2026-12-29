//! What a player takes off a mob that wears it: the block of a sulfur cube, with shears or with
//! the whole cube in a bucket, and the poppy of a copper golem.

use std::time::Duration;

use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::Other;

use crate::common;
use crate::common::clock::InGame;
use common::building::{HOTBAR, item};
use common::farm::{Farm, Used, farm_with, has};
use common::mobs::dropped;
use common::worlds::{entity_kind, others_until};

/// The inventory slot of the first hotbar slot.
const HELD: usize = HOTBAR as usize;
/// The equipment slot of a body, and the metadata index of a cube's size.
const BODY: u8 = 6;
const SIZE: u8 = 18;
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

/// Lets the cube of Ann's bucket out above her head; its ID and size.
async fn let_out(farm: &mut Farm) -> (i32, Option<i32>) {
    farm.instance.command("setblock 0 66 0 stone");
    farm.ann.look(0.0, -75.0).await.unwrap();
    farm.ann
        .use_item(InteractionHand::MainHand, (0.0, -75.0), 1)
        .await
        .unwrap();
    let wanted = entity_kind("sulfur_cube");
    let new = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut farm.ann, |got| got.iter().any(|o| new(o).is_some())).await;
    let id = got.iter().find_map(new).unwrap();
    let mut all = got;
    all.extend(
        farm.ann
            .others_in(Duration::from_millis(500))
            .await
            .unwrap(),
    );
    let size = all.iter().find_map(|o| match o {
        Other::Described { id: of, values } if *of == id => values.iter().find_map(|v| match v {
            (SIZE, EntityDataValue::Int { value }) => Some(value.0),
            _ => None,
        }),
        _ => None,
    });
    (id, size)
}

#[tokio::test]
async fn an_empty_bucket_takes_a_sulfur_cube_up_with_its_block() {
    let mut farm = farm_with("sulfur_cube", PLANKS, "bucket", "survival").await;
    let used = farm.click().await;
    let screen = used.screen.as_ref().unwrap();
    let held = screen.at(HELD).map(|s| s.item);
    assert_eq!(held, Some(item("sulfur_cube_bucket")), "{used:?}");
    assert!(
        format!("{:?}", screen.components).contains("SulfurCubeContent"),
        "{used:?}"
    );
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&farm.mob));
    assert!(used.got.iter().any(gone), "{used:?}");
    let fill = "Neutral minecraft:item.bucket.fill_sulfur_cube";
    assert!(has(&used.heard, fill), "{used:?}");

    let (cube, size) = let_out(&mut farm).await;
    assert_eq!(size, Some(2));
    farm.instance.command("give Ann shears");
    farm.ann.seen_in(Duration::from_millis(500)).await.unwrap();
    // Ann holds the empty bucket still; the shears went into the next slot.
    farm.ann.select_slot(1).await.unwrap();
    farm.mob = cube;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("oak_planks")], "{used:?}");
    farm.instance.shutdown().await;
}
