//! The gear of mobs: a client sees it, it protects, drops on death, is saved, and a mob that
//! may pick up items takes better gear from the ground.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::protocol::generated::types::{EntityDataValue, ItemStack};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::mobs_hurt::{config, next, spawned};
use common::building::{item, joined, start, world};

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
        seen.extend(ann.others_for(Duration::from_millis(900)).await.unwrap());
        instance.command("tp Ann @e[type=cow,limit=1]");
        seen.extend(ann.others_for(Duration::from_millis(200)).await.unwrap());
        ann.attack(cow).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    }
    seen.extend(ann.others_for(Duration::from_secs(1)).await.unwrap());
    assert!(!seen.contains(&Other::Signalled(cow, DIES)), "{seen:#?}");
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
    ann.others_for(Duration::from_millis(900)).await.unwrap();
    ann.attack(chicken).await.unwrap();
    let seen = next(&mut ann, |s| {
        s.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&chicken)))
    })
    .await;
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

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // What came with the join is gone, so she leaves and comes back to see the cow.
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_for(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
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
    ann.others_for(Duration::from_millis(500)).await.unwrap();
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
    ann.others_for(Duration::from_millis(500)).await.unwrap();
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

    // A bare bite takes 4 health on normal, and the sword adds 5.
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !seen.contains(&Fought::Health(11.0)) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.fought_for(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}
