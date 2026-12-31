//! What a player takes from a mob with shears or a brush in hand, as the player and others see
//! it.

use crate::common;
use common::building::{HOTBAR, item};
use common::farm::{acting_farm, farm, has, led, untied};
use common::mobs::{byte, dropped, spawned};

mod worn;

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
async fn a_bucket_milks_no_cow_without_a_plugin() {
    let mut farm = farm("cow", "bucket", "survival").await;
    let used = farm.click().await;
    // The client filled its bucket already, so it is shown the empty one again.
    let screen = used.screen.as_ref().unwrap();
    assert_eq!(
        screen.at(HELD).map(|s| s.item),
        Some(item("bucket")),
        "{used:?}"
    );
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_screaming_goat_screams_when_fed() {
    let mut farm = acting_farm("goat", "{IsScreamingGoat:1b}", "wheat").await;
    let used = farm.click().await;
    let eat = "Neutral minecraft:entity.goat.screaming.eat";
    assert!(has(&used.heard, eat), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_bucket_unties_a_led_cow() {
    let mut farm = led("cow", "bucket").await;
    let used = farm.click().await;
    assert!(untied(&used.got), "{used:?}");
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
