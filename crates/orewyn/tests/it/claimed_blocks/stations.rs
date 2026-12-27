//! Stations that a plugin runs: a furnace, a brewing stand and an enchanting table of
//! `test:stations` in front of a client
//! ([ADR-0563](../../../../../docs/adr/ADR-0563-plugins-run-station-blocks.md)).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

mod cartography;
mod cooking;
mod grind;
mod loom;
mod work;

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common::building::{joined, providers, registry_id, state_of, world};
use crate::common::inventory::{Player, some};
use crate::common::plugins::{Dir, config, stage};
use crate::containers::enchanting::set_experience;

const FLOOR: [i32; 3] = [2, 62, 0];
const BLOCK: [i32; 3] = [2, 63, 0];

/// A hotbar with `items` after the block, the block placed on the floor.
async fn place(instance: &Instance, ann: &mut Player, block: &str, items: &[&str]) {
    for item in std::iter::once(&block).chain(items) {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    ann.use_on(FLOOR).await;
    ann.wait(300).await;
}

fn stations() -> Dir {
    stations_and(&[])
}

/// The staged stations plugin, with these other packages.
fn stations_and(others: &[(&str, &[String])]) -> Dir {
    let manifest = "id = \"test:stations\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:log/write\", \"host:recipes/read\"]\n\
         [blocks]\n\"minecraft:furnace\" = [\"smelt\"]\n\
         \"minecraft:campfire\" = [\"smelt\"]\n\
         \"minecraft:soul_campfire\" = [\"smelt\"]\n\
         \"minecraft:brewing_stand\" = [\"brew\"]\n\
         \"minecraft:enchanting_table\" = [\"enchant\"]\n\
         \"minecraft:smithing_table\" = [\"smith\"]\n\
         \"minecraft:anvil\" = [\"forge\"]\n\
         \"minecraft:chipped_anvil\" = [\"forge\"]\n\
         \"minecraft:damaged_anvil\" = [\"forge\"]\n\
         \"minecraft:grindstone\" = [\"grind\"]\n\
         \"minecraft:loom\" = [\"weave\"]\n\
         \"minecraft:cartography_table\" = [\"chart\"]\n";
    let manifests = [manifest.to_owned()];
    let mut packages: Vec<(&str, &[String])> = vec![("orewyn_test_stations", &manifests)];
    packages.extend_from_slice(others);
    stage(&packages)
}

async fn start_in(dir: &Dir, save: &Path) -> Instance {
    start_with(dir, &world("survival", 0.5, Some(save))).await
}

async fn start_with(dir: &Dir, extra: &str) -> Instance {
    let config = config(dir, extra);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts")
}

/// Ann places `block` on the floor, takes `items` in the first slots of the hotbar and opens
/// the block with the empty hand.
async fn open(instance: &Instance, ann: &mut Player, block: &str, items: &[&str]) {
    place(instance, ann, block, items).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
}

/// Shift clicks each of the hotbar slots from the second one into the screen.
async fn put(ann: &mut Player, first_hotbar: i16, count: i16) {
    let window = ann.window();
    for at in 1..=count {
        ann.click(window, first_hotbar + at, 0, ContainerInput::QuickMove)
            .await;
    }
}

#[tokio::test]
async fn a_claimed_furnace_cooks_what_its_plugin_says_also_after_a_restart() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let save = save.path().join("world");
    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    open(&instance, &mut ann, "furnace", &["cobblestone 2", "coal"]).await;
    // Three slots and 27 of the main part before the hotbar.
    put(&mut ann, 30, 2).await;
    // The fuel burns and the arrow moves towards the plugin's time.
    ann.until(|p| p.data.get(&3) == Some(&100) && p.data.get(&2).is_some_and(|&c| c > 0))
        .await;
    assert!(ann.data[&0] > 0, "{:?}", ann.data);
    drop(ann);
    instance.shutdown().await;

    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.wait(12_000).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.wait(300).await;
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(2), some("diamond", 2));
    // Taking the output pays the plugin's experience: two points for each of the two.
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.experience.is_some_and(|e| e.1 >= 4)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_takes_what_a_claimed_furnace_made() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 hopper");
    instance.command(
        "setblock 2 64 0 furnace{Items:[{Slot:0b,id:\"minecraft:cobblestone\",count:1},\
         {Slot:1b,id:\"minecraft:coal\",count:1}]}",
    );
    ann.wait(300).await;
    ann.wait(8_000).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.wait(300).await;
    assert_eq!(ann.screen().at(0), some("diamond", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_stand_brews_what_its_plugin_says() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let items = ["water_bucket", "diamond", "blaze_powder"];
    open(&instance, &mut ann, "brewing_stand", &items).await;
    // Five slots and 27 of the main part before the hotbar. The bucket, which does not stack, goes to a
    // bottle slot.
    put(&mut ann, 32, 3).await;
    ann.until(|p| p.data.get(&2) == Some(&60)).await;
    ann.wait(4_000).await;
    assert_eq!(ann.screen().at(0), some("lava_bucket", 1));
    assert_eq!(ann.screen().at(3), None);
    assert_eq!(
        ann.client.block_at(BLOCK[0], BLOCK[1], BLOCK[2]),
        state_of("brewing_stand[has_bottle_0=true,has_bottle_1=false,has_bottle_2=false]")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_table_offers_and_takes_what_its_plugin_says() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let save = save.path().join("world");
    let instance = start_in(&dir, &save).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, 30, 42);

    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let items = ["stick", "lapis_lazuli 5"];
    open(&instance, &mut ann, "enchanting_table", &items).await;
    assert_eq!(
        ann.opened.expect("a screen").1,
        registry_id("menu", "enchantment")
    );
    // The item, the lapis lazuli and 27 main slots before the hotbar.
    put(&mut ann, 29, 2).await;
    ann.until(|p| p.data.get(&2) == Some(&10)).await;
    // The levels of the three buttons, and the enchantment that the third names.
    assert_eq!([ann.data[&0], ann.data[&1], ann.data[&2]], [1, 0, 10]);
    assert_eq!(ann.data[&9], 3, "{:?}", ann.data);
    let window = ann.window();
    ann.client.click_button(window, 2).await.unwrap();
    ann.until(|p| p.experience == Some((23, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("iron_sword", 1));
    assert_eq!(ann.screen().at(1), some("lapis_lazuli", 2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_beside_a_claimed_stand_fills_the_fuel_slot() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 brewing_stand");
    instance.command(
        "setblock 1 63 0 hopper[facing=east]{Items:[{Slot:0b,id:\"minecraft:blaze_powder\",\
         count:1}]}",
    );
    ann.wait(1_000).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.wait(300).await;
    assert_eq!(ann.screen().at(0), None);
    // The stand takes the powder as fuel at once: twenty uses.
    assert_eq!(ann.data.get(&1), Some(&20), "{:?}", ann.data);
    instance.shutdown().await;
}
