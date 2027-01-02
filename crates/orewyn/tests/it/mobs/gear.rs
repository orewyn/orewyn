//! The gear of mobs: a client sees it, it protects, drops on death, is saved, and a mob that
//! may pick up items takes better gear from the ground.

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::protocol::generated::types::{EntityDataValue, ItemStack};
use orewyn::tools::testclient::{Fought, Other, TestClient};
use orewyn_shared::nbt::Tag;

use crate::common;
use crate::common::scene;
use crate::mobs_hurt::{config, next, spawned};
use crate::placed_with_data::{self, compound, entity, schematic, text};
use crate::schematic_entities::paster;
use common::building::{item, joined, rejoined, start, with_mobs, world};
use common::mobs::removed;
use common::worlds::no_others_for;

const MAIN_HAND: u8 = 0;
const HEAD: u8 = 5;
const DIES: i8 = 3;
const ARMOUR: &str = "{equipment:{head:{id:\"minecraft:diamond_helmet\"},\
     chest:{id:\"minecraft:diamond_chestplate\"},legs:{id:\"minecraft:diamond_leggings\"},\
     feet:{id:\"minecraft:diamond_boots\"}}}";

/// What `seen` says the mob `id` now has in `slot`; the last word wins.
fn slot_of(seen: &[Other], id: i32, slot: u8) -> Option<i32> {
    let last = seen.iter().rev().find_map(|o| match o {
        Other::Equipped { id: of, slots } if *of == id => slots
            .iter()
            .find(|(s, _)| *s == slot)
            .map(|(_, item)| *item),
        _ => None,
    });
    last.flatten()
}

/// Summons a mob and waits until a client sees it with `slot` filled.
async fn summoned(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    what: &str,
    data: &str,
    slot: u8,
) -> (i32, Vec<Other>) {
    instance.command(&format!("summon {what} 1.5 63 0.5 {data}"));
    let seen = next(ann, |s| {
        spawned(s, what)
            .first()
            .is_some_and(|&id| slot_of(s, id, slot).is_some())
    })
    .await;
    (spawned(&seen, what)[0], seen)
}

#[tokio::test]
async fn a_summoned_mob_wears_and_holds_what_its_data_says() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{equipment:{mainhand:{id:\"minecraft:iron_sword\",count:1},\
                head:{id:\"minecraft:iron_helmet\"}}}";
    let (zombie, seen) = summoned(&instance, &mut ann, "zombie", data, HEAD).await;
    assert_eq!(slot_of(&seen, zombie, HEAD), Some(item("iron_helmet")));
    assert_eq!(slot_of(&seen, zombie, MAIN_HAND), Some(item("iron_sword")));
    instance.shutdown().await;
}

#[tokio::test]
async fn armour_lowers_the_damage_that_a_mob_takes() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    let (cow, _) = summoned(&instance, &mut ann, "cow", ARMOUR, HEAD).await;
    // Ten health and six damage for each swing: a bare cow is dead after two.
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.extend(ann.others_in(Duration::from_millis(900)).await.unwrap());
        instance.command("tp Ann @e[type=cow,limit=1]");
        seen.extend(ann.others_in(Duration::from_millis(200)).await.unwrap());
        ann.attack(cow).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    }
    let death = Other::Signalled(cow, DIES);
    seen.extend(no_others_for(&mut ann, 1_000, |o| *o == death).await);
    assert!(!seen.contains(&death), "{seen:#?}");
    instance.shutdown().await;
}

/// The items that lie where `seen` spawned one, by their network ID.
fn dropped(seen: &[Other]) -> Vec<i32> {
    let drops = spawned(seen, "item");
    seen.iter()
        .filter_map(|o| match o {
            Other::Described { id, values } if drops.contains(id) => Some(values),
            _ => None,
        })
        .flatten()
        .filter_map(|(_, value)| match value {
            EntityDataValue::ItemStack {
                value: ItemStack::Stack { item, .. },
            } => Some(item.0),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_dead_mob_drops_the_gear_that_its_chances_say() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    let data = "{equipment:{head:{id:\"minecraft:iron_helmet\"},\
                feet:{id:\"minecraft:iron_boots\"}},drop_chances:{head:2f,feet:0f}}";
    let (chicken, _) = summoned(&instance, &mut ann, "chicken", data, HEAD).await;
    ann.others_in(Duration::from_millis(900)).await.unwrap();
    ann.attack(chicken).await.unwrap();
    let seen = next(&mut ann, |s| removed(s, chicken)).await;
    let drops = dropped(&seen);
    assert!(drops.contains(&item("iron_helmet")), "{seen:#?}");
    assert!(!drops.contains(&item("iron_boots")), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn gear_is_saved_with_the_mob() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{equipment:{head:{id:\"minecraft:iron_helmet\"}}}";
    summoned(&instance, &mut ann, "cow", data, HEAD).await;
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    let seen = next(&mut ann, |s| {
        spawned(s, "cow")
            .first()
            .is_some_and(|&id| slot_of(s, id, HEAD).is_some())
    })
    .await;
    let cow = spawned(&seen, "cow")[0];
    assert_eq!(slot_of(&seen, cow, HEAD), Some(item("iron_helmet")));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_that_may_pick_up_takes_better_gear_from_the_ground() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{CanPickUpLoot:1b,equipment:{head:{id:\"minecraft:leather_helmet\"}}}";
    let (zombie, _) = summoned(&instance, &mut ann, "zombie", data, HEAD).await;
    // Out of reach, so that she does not take the item before the zombie can.
    instance.command("tp Ann 8.5 63 0.5");
    instance.command(
        "setblock 2 63 0 dropper[facing=west]{Items:[{Slot:0b,id:\"minecraft:iron_helmet\",count:1}]}",
    );
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    instance.command("setblock 3 63 0 redstone_block");
    let seen = next(&mut ann, |s| {
        slot_of(s, zombie, HEAD) == Some(item("iron_helmet"))
    })
    .await;
    assert_eq!(slot_of(&seen, zombie, HEAD), Some(item("iron_helmet")));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_from_a_spawn_egg_wears_what_the_egg_says() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{id:\"minecraft:zombie\",equipment:{head:{id:\"minecraft:golden_helmet\"}}}";
    instance.command(&format!(
        "setblock 2 63 0 dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:zombie_spawn_egg\",\
         count:1,components:{{\"minecraft:entity_data\":{data}}}}}]}}"
    ));
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    instance.command("setblock 3 63 0 redstone_block");
    let seen = next(&mut ann, |s| {
        spawned(s, "zombie")
            .first()
            .is_some_and(|&id| slot_of(s, id, HEAD).is_some())
    })
    .await;
    let zombie = spawned(&seen, "zombie")[0];
    assert_eq!(slot_of(&seen, zombie, HEAD), Some(item("golden_helmet")));
    instance.shutdown().await;
}

#[tokio::test]
async fn the_weapon_of_a_mob_raises_what_it_deals() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let data = "{equipment:{mainhand:{id:\"minecraft:iron_sword\"}}}";
    let (wolf, _) = summoned(&instance, &mut ann, "wolf", data, MAIN_HAND).await;
    ann.attack(wolf).await.unwrap();

    // A bite takes 4 and the sword adds 5: 5.5 on easy, the difficulty of the world.
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !seen.contains(&Fought::Health(14.5)) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_takes_an_item_that_no_player_can_for_its_negative_delay() {
    let stack = Tag::Compound(compound([
        ("id", text("minecraft:iron_sword")),
        ("count", Tag::Int(1)),
    ]));
    let sword = compound([("Item", stack), ("PickupDelay", Tag::Short(-1))]);
    let loots = compound([("CanPickUpLoot", Tag::Byte(1))]);
    let dir = scene::add(paster(&schematic(vec![
        entity("minecraft:item", [4.5, 0.0, 0.5], &sword),
        entity("minecraft:zombie", [4.5, 0.0, 0.5], &loots),
    ])));
    let saved = with_mobs(&world("survival", 0.5, None));
    let instance = placed_with_data::start(&common::plugins::config(&dir, &saved)).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();
    next(&mut ann, |s| {
        spawned(s, "zombie")
            .first()
            .is_some_and(|&id| slot_of(s, id, MAIN_HAND) == Some(item("iron_sword")))
    })
    .await;
    instance.shutdown().await;
}
