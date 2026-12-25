//! What a dispenser's shears and brush take from the mob in front, as a second player sees it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand,
};

use crate::common;
use common::building::{item, world};
use common::worlds::{entity_kind, others_until};

mod farm;

use farm::{creative, farm, of_item};

/// The metadata index of the looks of a sheep and of a snow golem.
const SHEEP: u8 = 18;
const GOLEM: u8 = 16;

/// The byte that `of` says the entity has now at `index`.
fn byte(of: &[Other], entity: i32, index: u8) -> Option<i8> {
    of.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == entity => values.iter().find_map(|v| match v {
            (i, EntityDataValue::Byte { value }) if *i == index => Some(*value),
            _ => None,
        }),
        _ => None,
    })
}

fn spawned(of: &[Other], kind: &str) -> usize {
    let wanted = entity_kind(kind);
    of.iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == wanted))
        .count()
}

#[tokio::test]
async fn shears_take_the_wool_of_a_sheep_once() {
    let mut farm = farm("sheep", "shears", &creative()).await;
    let (got, heard) = farm.pulse().await;
    let wool = farm.dropped();
    let count = wool.get(&item("white_wool")).copied().unwrap_or_default();
    assert!((1..=3).contains(&count) && wool.len() == 1, "{got:?}");
    assert_eq!(byte(&got, farm.mob, SHEEP), Some(0x10), "{got:?}");
    assert!(
        heard.contains(&"Block minecraft:entity.sheep.shear".to_owned()),
        "{heard:?}"
    );

    let (got, heard) = farm.pulse().await;
    assert_eq!(farm.dropped(), wool, "{got:?}");
    assert!(
        !heard.contains(&"Block minecraft:entity.sheep.shear".to_owned()),
        "{heard:?}"
    );
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_take_the_pumpkin_of_a_snow_golem() {
    let mut farm = farm("snow_golem", "shears", &creative()).await;
    let (got, _) = farm.pulse().await;
    assert_eq!(farm.dropped(), of_item("carved_pumpkin", 1), "{got:?}");
    assert_eq!(byte(&got, farm.mob, GOLEM), Some(0), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_turn_a_mooshroom_into_a_cow() {
    let mut farm = farm("mooshroom", "shears", &creative()).await;
    let (got, _) = farm.pulse().await;
    assert_eq!(farm.dropped(), of_item("red_mushroom", 5), "{got:?}");
    assert_eq!(spawned(&got, "cow"), 1, "{got:?}");
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&farm.mob));
    assert!(got.iter().any(gone), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_take_two_mushrooms_off_a_bogged() {
    let mut farm = farm("bogged", "shears", &creative()).await;
    let (got, _) = farm.pulse().await;
    let mushrooms = [item("brown_mushroom"), item("red_mushroom")];
    let taken = farm.dropped();
    assert_eq!(taken.values().sum::<i32>(), 2, "{got:?}");
    assert!(taken.keys().all(|t| mushrooms.contains(t)), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_brush_takes_a_scute_off_an_armadillo_and_wears_out_after_four() {
    // A brush has 64 uses, and each scute costs 16.
    let mut farm = farm("armadillo", "brush", &creative()).await;
    for scutes in 1..=4 {
        let (got, heard) = farm.pulse().await;
        assert_eq!(
            farm.dropped(),
            of_item("armadillo_scute", scutes),
            "{got:?}"
        );
        assert!(
            heard.contains(&"Neutral minecraft:entity.armadillo.brush".to_owned()),
            "{heard:?}"
        );
    }
    let (got, _) = farm.pulse().await;
    assert_eq!(farm.dropped(), of_item("armadillo_scute", 4), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_cut_the_leashes_of_a_knot_on_a_fence() {
    // Only mobs that act can be led, which needs physics.
    let physics = "physics = \"vanilla:physics\"\ngenerator";
    let config = world("survival", 0.5, None).replace("generator", physics);
    let mut farm = farm("sheep", "shears", &config).await;
    farm.instance.command("give Ann lead 1");
    farm.ann
        .use_entity(farm.mob, InteractionHand::MainHand)
        .await
        .unwrap();
    let linked = |o: &Other| matches!(o, Other::Linked { dest, .. } if *dest != 0);
    others_until(&mut farm.bob, |got| got.iter().any(linked)).await;
    farm.instance.command("setblock 2 63 0 oak_fence");
    farm.ann
        .use_item_on([2, 63, 0], BlockFace::Up, 1)
        .await
        .unwrap();
    let knot = entity_kind("leash_knot");
    let tied = |o: &Other| matches!(o, Other::Spawned { kind, .. } if *kind == knot);
    others_until(&mut farm.bob, |got| got.iter().any(tied)).await;

    let (got, heard) = farm.pulse().await;
    let cut = |o: &Other| matches!(o, Other::Linked { dest: 0, .. });
    assert!(got.iter().any(cut), "{got:?}");
    assert_eq!(farm.dropped(), of_item("lead", 1), "{got:?}");
    let snip = "Neutral minecraft:item.shears.snip".to_owned();
    assert!(heard.contains(&snip), "{heard:?}");
    farm.instance.shutdown().await;
}
