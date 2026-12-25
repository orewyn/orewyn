//! What a player takes from a mob with shears, a brush, a bucket or a bowl in hand, as the
//! player and others see it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::Seen;

use crate::common;
use common::building::{HOTBAR, item};
use common::farm::{acting_farm, farm, farm_with, has, led, untied};
use common::mobs::{byte, dropped, spawned};

/// The inventory slot of the first hotbar slot.
const HELD: usize = HOTBAR as usize;
/// The metadata index of the looks of a sheep.
const SHEEP: u8 = 18;

#[tokio::test]
async fn shears_take_the_wool_of_a_sheep_once_and_wear() {
    let mut farm = farm("sheep", "shears", "survival").await;
    let used = farm.click().await;
    let wool = dropped(&used.got);
    assert!((1..=3).contains(&wool.len()), "{used:?}");
    assert!(wool.iter().all(|&w| w == item("white_wool")), "{used:?}");
    assert_eq!(byte(&used.got, farm.mob, SHEEP), Some(0x10), "{used:?}");
    assert!(
        has(&used.heard, "Player minecraft:entity.sheep.shear"),
        "{used:?}"
    );
    let shears = used.screen.as_ref().and_then(|s| s.at(HELD)).unwrap();
    assert_eq!(
        (shears.item, shears.damage),
        (item("shears"), 1),
        "{used:?}"
    );

    let used = farm.click().await;
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_turn_a_mooshroom_into_a_cow_by_hand() {
    let mut farm = farm("mooshroom", "shears", "survival").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("red_mushroom"); 5], "{used:?}");
    assert_eq!(spawned(&used.got, "cow"), 1, "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_brush_takes_a_scute_by_hand_and_wears_by_sixteen() {
    let mut farm = farm("armadillo", "brush", "survival").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("armadillo_scute")], "{used:?}");
    let brush = used.screen.as_ref().and_then(|s| s.at(HELD)).unwrap();
    assert_eq!((brush.item, brush.damage), (item("brush"), 16), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_bucket_milks_a_cow_and_a_goat() {
    for (kind, sound) in [("cow", "cow"), ("goat", "goat"), ("mooshroom", "cow")] {
        let mut farm = farm(kind, "bucket", "survival").await;
        let used = farm.click().await;
        let screen = used.screen.as_ref().unwrap();
        assert_eq!(
            screen.at(HELD).map(|s| s.item),
            Some(item("milk_bucket")),
            "{used:?}"
        );
        assert_eq!(screen.total(item("bucket")), 0, "{used:?}");
        let milk = format!("Player minecraft:entity.{sound}.milk");
        assert!(has(&used.heard, &milk), "{used:?}");
        // Ann's client played it already.
        assert!(!has(&used.own, &milk), "{used:?}");
        farm.instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_screaming_goat_screams_when_milked_and_fed() {
    let screams = "{IsScreamingGoat:1b}";
    let mut farm = farm_with("goat", screams, "bucket", "survival").await;
    let used = farm.click().await;
    let milk = "Player minecraft:entity.goat.screaming.milk";
    assert!(has(&used.heard, milk), "{used:?}");
    farm.instance.shutdown().await;

    let mut farm = acting_farm("goat", screams, "wheat").await;
    let used = farm.click().await;
    let eat = "Neutral minecraft:entity.goat.screaming.eat";
    assert!(has(&used.heard, eat), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn creative_mode_keeps_the_bucket_and_gets_one_milk() {
    let mut farm = farm("cow", "bucket", "creative").await;
    farm.click().await;
    farm.click().await;
    // The inventory is shown again when it changes.
    farm.instance.command("give Ann stone");
    let got = farm.ann.seen_for(Duration::from_secs(1)).await.unwrap();
    let screen = got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s),
        _ => None,
    });
    let screen = screen.unwrap();
    assert_eq!(screen.total(item("bucket")), 1, "{screen:?}");
    assert_eq!(screen.total(item("milk_bucket")), 1, "{screen:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_bowl_takes_stew_from_a_mooshroom_but_not_from_a_cow() {
    let mut farm = farm("mooshroom", "bowl", "survival").await;
    let used = farm.click().await;
    let held = used.screen.as_ref().and_then(|s| s.at(HELD));
    assert_eq!(
        held.map(|s| s.item),
        Some(item("mushroom_stew")),
        "{used:?}"
    );
    assert!(
        has(&used.heard, "Neutral minecraft:entity.mooshroom.milk"),
        "{used:?}"
    );
    farm.instance.shutdown().await;

    let mut farm = common::farm::farm("cow", "bowl", "survival").await;
    let used = farm.click().await;
    assert!(used.screen.is_none(), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_bucket_unties_a_led_cow_before_it_milks_it() {
    let mut farm = led("cow", "bucket").await;
    let used = farm.click().await;
    assert!(untied(&used.got), "{used:?}");
    assert!(
        !has(&used.heard, "Player minecraft:entity.cow.milk"),
        "{used:?}"
    );

    let used = farm.click().await;
    assert!(
        has(&used.heard, "Player minecraft:entity.cow.milk"),
        "{used:?}"
    );
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_cut_the_leash_of_a_sheep_before_they_shear_it() {
    let mut farm = led("sheep", "shears").await;
    let used = farm.click().await;
    assert!(untied(&used.got), "{used:?}");
    assert!(
        has(&used.heard, "Player minecraft:item.shears.snip"),
        "{used:?}"
    );
    assert_eq!(byte(&used.got, farm.mob, SHEEP), None, "{used:?}");
    farm.instance.shutdown().await;
}
