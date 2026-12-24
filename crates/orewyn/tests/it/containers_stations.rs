//! The stations, the special recipes and the campfire: what a client sees at each
//! (milestone 0.2.2).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::io::Write as _;
use std::path::Path;

use crate::common;

use common::building::{assert_blocks, item, joined, start, state_of, world};
use common::inventory::{Player, some};
use flate2::Compression;
use flate2::write::GzEncoder;
use orewyn::instance::Instance;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, UntrustedComponentPatch, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};

/// Writes the map `id` of a save, as vanilla does, and takes its ID.
fn saved_map(save: &Path, id: i32) {
    let data = NbtCompound::new()
        .with("dimension", Nbt::String("minecraft:overworld".into()))
        .with("xCenter", Nbt::Int(0))
        .with("zCenter", Nbt::Int(0))
        .with("colors", Nbt::ByteArray(vec![0; 16384]));
    let last = NbtCompound::new().with("map", Nbt::Int(id));
    for (name, data) in [(format!("{id}.dat"), data), ("last_id.dat".into(), last)] {
        let root = NbtCompound::new().with("data", Nbt::Compound(data));
        let mut raw = Vec::new();
        root.encode_named("", &mut raw);
        let path = save.join("data/minecraft/maps").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut gz = GzEncoder::new(std::fs::File::create(path).unwrap(), Compression::default());
        gz.write_all(&raw).unwrap();
        gz.finish().unwrap();
    }
}

fn read_map(save: &Path, id: i32) -> NbtCompound {
    let path = save.join(format!("data/minecraft/maps/{id}.dat"));
    let root = read_gzip_nbt(&path).unwrap();
    root.get("data").and_then(Nbt::as_compound).unwrap().clone()
}

/// A creative client puts the map `id` in a slot of its own window.
fn map_in_hotbar(slot: i16, id: i32) -> SetCreativeModeSlot {
    let map = Delimited(DataComponent::MapId { value: VarInt(id) });
    SetCreativeModeSlot {
        slot,
        item: UntrustedItemStack::Stack {
            count: VarInt(1),
            item: VarInt(item("filled_map")),
            components: UntrustedComponentPatch {
                changes: Patch {
                    added: vec![map],
                    removed: Vec::new(),
                },
            },
        },
    }
}

/// The top of the floor block under each placed block.
const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

/// Ann with the items in the hotbar, in order, in survival.
async fn ann_with(instance: &Instance, items: &[&str]) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    for item in items {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    ann
}

/// Places the first item on the floor and uses it with an empty hand.
async fn place_and_open(ann: &mut Player) {
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
}

#[tokio::test]
async fn a_stonecutter_cuts_the_chosen_recipe() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["stonecutter", "stone 10"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // The input, the result, 27 main slots, then the hotbar, whose second slot has the stone.
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.client.click_button(window, 0).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("stone", 10));
    assert!(ann.screen().at(1).is_some(), "{:?}", ann.screen());
    assert_eq!(ann.data.get(&0), Some(&0));
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert!(ann.screen().cursor.is_some());
    assert_eq!(ann.screen().at(0), some("stone", 9));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cartography_table_copies_a_map() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["cartography_table", "filled_map", "map"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), some("filled_map", 2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cartography_table_scales_and_locks_a_saved_map() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0);
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start(&config, "stone").await;
    let mut ann = ann_with(&instance, &["cartography_table"]).await;
    // `give` takes no components, so a creative slot brings the map of the save.
    ann.client.send_packet(&map_in_hotbar(37, 0)).await.unwrap();
    ann.wait(300).await;
    for item in ["paper", "glass_pane"] {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar. The map and the paper.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), some("filled_map", 1));
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(read_map(dir.path(), 1).get("scale"), Some(&Nbt::Byte(1)));
    assert_eq!((ann.screen().at(0), ann.screen().at(1)), (None, None));
    // The scaled map went to the last slot of the hotbar, and the pane is still in its own.
    ann.click(window, 38, 0, ContainerInput::QuickMove).await;
    ann.click(window, 33, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    let locked = read_map(dir.path(), 2);
    assert_eq!(locked.get("locked"), Some(&Nbt::Byte(1)));
    assert_eq!(locked.get("scale"), Some(&Nbt::Byte(1)));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_smithing_table_trims_armour_once() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let items = [
        "smithing_table",
        "bolt_armor_trim_smithing_template 2",
        "iron_boots",
        "diamond 2",
    ];
    let mut ann = ann_with(&instance, &items).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Three inputs, the result and 27 main slots are before the hotbar.
    for from in [32, 33, 34] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.screen().at(3), some("iron_boots", 1));
    let trimmed = ann.screen().components.iter().find(|c| c.0 == 3);
    assert!(
        trimmed.is_some_and(|c| c.1.contains("Trim")),
        "{:?}",
        ann.screen()
    );
    ann.click(window, 3, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    let screen = ann.screen();
    assert_eq!(screen.at(0), some("bolt_armor_trim_smithing_template", 1));
    assert_eq!((screen.at(1), screen.at(2)), (None, some("diamond", 1)));
    // The same trim again makes nothing.
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(1), some("iron_boots", 1));
    assert_eq!(ann.screen().at(3), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn leather_armour_is_dyed_in_the_inventory_grid() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["leather_chestplate", "red_dye"]).await;
    for (from, to) in [(36, 1), (37, 2)] {
        ann.pick(from).await;
        ann.pick(to).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.own.at(0), some("leather_chestplate", 1));
    ann.pick(0).await;
    ann.wait(300).await;
    assert_eq!((ann.own.at(1), ann.own.at(2)), (None, None));
    assert_eq!(ann.own.cursor, some("leather_chestplate", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn food_cooks_on_a_campfire_and_drops_when_it_is_done() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["campfire", "beef"]).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(1).await.unwrap();
    ann.use_on(PLACED).await;
    assert_eq!(ann.own.total(item("beef")), 0);
    ann.client.select_slot(8).await.unwrap();
    // 600 ticks, then it drops and Ann, who stands beside the fire, walks into it.
    ann.wait(32_000).await;
    instance.command("tp Ann 2.5 63.5 0.5");
    ann.wait(2_000).await;
    assert_eq!(ann.own.total(item("cooked_beef")), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sneaking_player_keeps_two_chests_apart() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["chest 2"]).await;
    ann.use_on([2, 62, 2]).await;
    ann.client.sneak(true).await.unwrap();
    ann.use_on([3, 62, 2]).await;
    assert_blocks(
        &ann.client,
        &[
            ([2, 63, 2], state_of("chest[facing=north,type=single]")),
            ([3, 63, 2], state_of("chest[facing=north,type=single]")),
        ],
    );
    instance.shutdown().await;
}
