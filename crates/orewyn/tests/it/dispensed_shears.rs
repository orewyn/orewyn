//! What a dispenser's shears and brush take from the mob in front, as a second player sees it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    EntityDataValue, InteractionHand, ItemStack,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{item, joined, start, world};
use common::worlds::{entity_kind, others_until, seen};

/// The metadata index of a dropped item's stack, and of the looks of a sheep or snow golem.
const STACK: u8 = 8;
const SHEEP: u8 = 18;
const GOLEM: u8 = 16;

fn creative() -> String {
    world("creative", 0.5, None)
}

struct Farm {
    instance: Instance,
    /// Hears the sounds.
    ann: TestClient,
    /// Sees the entities.
    bob: TestClient,
    /// The mob in front of the dispenser.
    mob: i32,
}

/// A mob of `kind` in the block at (2, 63, 0), with a dispenser beside it that holds one
/// `tool`.
async fn farm(kind: &str, tool: &str, config: &str) -> Farm {
    let instance = start(config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command(&format!(
        "setblock 3 63 0 dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:{tool}\",count:1}}]}}"
    ));
    instance.command(&format!("summon {kind} 2.5 63 0.5"));
    let wanted = entity_kind(kind);
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut bob, |got| got.iter().any(|o| of(o).is_some())).await;
    let mob = got.iter().find_map(of).unwrap();
    Farm {
        instance,
        ann,
        bob,
        mob,
    }
}

impl Farm {
    /// What happens when the dispenser is powered once: what is seen and the sounds heard.
    async fn pulse(&mut self) -> (Vec<Other>, Vec<String>) {
        self.instance.command("setblock 4 63 0 redstone_block");
        let got = self.bob.others_for(Duration::from_secs(1)).await.unwrap();
        let heard = seen(&mut self.ann, 500).await;
        self.instance.command("setblock 4 63 0 air");
        self.bob
            .others_for(Duration::from_millis(300))
            .await
            .unwrap();
        let names = heard.into_iter().filter_map(|s| match s {
            Seen::PlayedSound { name, category, .. } => Some(format!("{category} {name}")),
            _ => None,
        });
        (got, names.collect())
    }
}

/// The stack that each new item entity showed first. A later count of 2 is two that merged.
fn dropped(of: &[Other]) -> Vec<i32> {
    let stack = |wanted: i32| {
        of.iter().find_map(|o| match o {
            Other::Described { id, values } if *id == wanted => {
                values.iter().find_map(|v| match v {
                    (
                        STACK,
                        EntityDataValue::ItemStack {
                            value: ItemStack::Stack { item, .. },
                        },
                    ) => Some(item.0),
                    _ => None,
                })
            }
            _ => None,
        })
    };
    let kind_of_items = entity_kind("item");
    of.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == kind_of_items => stack(*id),
            _ => None,
        })
        .collect()
}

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
    let wool = dropped(&got);
    assert!((1..=3).contains(&wool.len()), "{got:?}");
    assert!(wool.iter().all(|&w| w == item("white_wool")), "{got:?}");
    assert_eq!(byte(&got, farm.mob, SHEEP), Some(0x10), "{got:?}");
    assert!(
        heard.contains(&"Block minecraft:entity.sheep.shear".to_owned()),
        "{heard:?}"
    );

    let (got, heard) = farm.pulse().await;
    assert_eq!(dropped(&got), Vec::<i32>::new(), "{got:?}");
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
    assert_eq!(dropped(&got), [item("carved_pumpkin")], "{got:?}");
    assert_eq!(byte(&got, farm.mob, GOLEM), Some(0), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_turn_a_mooshroom_into_a_cow() {
    let mut farm = farm("mooshroom", "shears", &creative()).await;
    let (got, _) = farm.pulse().await;
    assert_eq!(dropped(&got), [item("red_mushroom"); 5], "{got:?}");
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
    let taken = dropped(&got);
    assert_eq!(taken.len(), 2, "{got:?}");
    assert!(taken.iter().all(|t| mushrooms.contains(t)), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_brush_takes_a_scute_off_an_armadillo_and_wears_out_after_four() {
    // A brush has 64 uses, and each scute costs 16.
    let mut farm = farm("armadillo", "brush", &creative()).await;
    for _ in 0..4 {
        let (got, heard) = farm.pulse().await;
        assert_eq!(dropped(&got), [item("armadillo_scute")], "{got:?}");
        assert!(
            heard.contains(&"Neutral minecraft:entity.armadillo.brush".to_owned()),
            "{heard:?}"
        );
    }
    let (got, _) = farm.pulse().await;
    assert_eq!(dropped(&got), Vec::<i32>::new(), "{got:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_cut_the_leashes_that_the_player_in_front_holds() {
    // Only mobs that act can be led, which needs physics.
    let config = world("survival", 0.5, None)
        .replace("generator", "physics = \"vanilla:physics\"\ngenerator");
    let mut farm = farm("sheep", "shears", &config).await;
    farm.instance.command("give Ann lead 1");
    farm.ann
        .use_entity(farm.mob, InteractionHand::MainHand)
        .await
        .unwrap();
    let linked = |o: &Other| matches!(o, Other::Linked { dest, .. } if *dest != 0);
    others_until(&mut farm.bob, |got| got.iter().any(linked)).await;
    farm.ann.move_to(2.5, 63.0, 0.5).await.unwrap();

    let (got, heard) = farm.pulse().await;
    let cut = |o: &Other| matches!(o, Other::Linked { dest: 0, .. });
    assert!(got.iter().any(cut), "{got:?}");
    assert_eq!(dropped(&got), [item("lead")], "{got:?}");
    assert!(
        heard.contains(&"Player minecraft:item.shears.snip".to_owned()),
        "{heard:?}"
    );
    farm.instance.shutdown().await;
}
