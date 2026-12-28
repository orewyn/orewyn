//! A claimed cartography table: which maps it takes, and what becomes of them.

use std::io::Write as _;
use std::path::Path;

use crate::common;

use common::building::{item, joined, world};
use common::inventory::{Player, some};
use flate2::Compression;
use flate2::write::GzEncoder;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, UntrustedComponentPatch, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Delimited, Patch, VarInt};

use super::{BLOCK, place, start_with, stations};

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

/// Opens the placed table with the empty hand.
async fn use_it(ann: &mut Player) {
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
}

#[tokio::test]
async fn a_cartography_table_copies_a_saved_map() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0);
    let plugins = stations();
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start_with(&plugins, &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    place(&instance, &mut ann, "cartography_table", &[]).await;
    ann.client.send_packet(&map_in_hotbar(37, 0)).await.unwrap();
    ann.wait(300).await;
    instance.command("give Ann map");
    ann.wait(300).await;
    use_it(&mut ann).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), some("filled_map", 2));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_map_without_saved_data_is_not_copied() {
    let dir = tempfile::tempdir().unwrap();
    let plugins = stations();
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start_with(&plugins, &config).await;
    // A filled map without `map_id`, an empty map, and a `map_id` of no saved map.
    let items = ["filled_map", "map"];
    let mut ann = Player::new(joined(&instance, "Ann").await);
    place(&instance, &mut ann, "cartography_table", &items).await;
    ann.client.send_packet(&map_in_hotbar(39, 7)).await.unwrap();
    ann.wait(300).await;
    use_it(&mut ann).await;
    let window = ann.window();
    // Without a `map_id` it is not a map to the table, so the first slot stays free.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), None);
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.click(window, 33, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("filled_map", 1));
    assert_eq!(ann.screen().at(1), some("map", 1));
    assert_eq!(ann.screen().at(2), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cartography_table_scales_and_locks_a_saved_map() {
    let dir = tempfile::tempdir().unwrap();
    saved_map(dir.path(), 0);
    let plugins = stations();
    let config = world("creative", 0.5, Some(dir.path()));
    let instance = start_with(&plugins, &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    place(&instance, &mut ann, "cartography_table", &[]).await;
    // `give` takes no components, so a creative slot brings the map of the save.
    ann.client.send_packet(&map_in_hotbar(37, 0)).await.unwrap();
    ann.wait(300).await;
    for item in ["paper", "glass_pane"] {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    use_it(&mut ann).await;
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
