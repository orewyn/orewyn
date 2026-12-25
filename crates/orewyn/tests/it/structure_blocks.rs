//! Structure blocks: an operator loads a structure turned and flipped, saves a box, and
//! detects its size from corner blocks.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::{Path, PathBuf};

use crate::common;

use common::building::{dig, item, joined, place, start, state_of, world};
use common::lists::Lists;
use common::worlds::{message, seen};
use orewyn::instance::Instance;
use orewyn::model::{Structure, StructureBlock};
use orewyn::storage::anvil::{read_structure, write_structure};
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, Mirror, PlayerActionKind, Rotation, StructureBlockFlags, StructureMode,
    StructureUpdateType,
};
use orewyn::tools::testclient::protocol::{BoundedString, Nbt, Position, VarLong};
use orewyn::tools::testclient::{Seen, TestClient};

/// The structure block that loads and saves, above the block of `[1, 62, 2]`.
const AT: [i32; 3] = [1, 63, 2];

fn block(pos: [i32; 3], name: &str, properties: &[(&str, &str)]) -> StructureBlock {
    let owned = |p: &(&str, &str)| (p.0.to_owned(), p.1.to_owned());
    StructureBlock {
        pos,
        name: format!("minecraft:{name}"),
        properties: properties.iter().map(owned).collect(),
        nbt: None,
    }
}

/// A stair that faces east, with stone to its east.
fn pair() -> Structure {
    Structure {
        size: [2, 1, 1],
        entities: Vec::new(),
        blocks: vec![
            block([0, 0, 0], "oak_stairs", &[("facing", "east")]),
            block([1, 0, 0], "stone", &[]),
        ],
    }
}

fn file(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("generated/acme/structure/{name}.nbt"))
}

/// A creative world kept in a folder that holds `acme:pair`, with Ann, an operator.
async fn placed(name: &str) -> (Instance, TestClient, PathBuf) {
    let folder = std::env::temp_dir().join(format!("orewyn-{name}-world-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(file(&folder, "pair").parent().unwrap()).unwrap();
    write_structure(&file(&folder, "pair"), &pair(), 1).unwrap();
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, Some(&folder));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    seen(&mut ann, 600).await;
    (instance, ann, folder)
}

/// A screen that loads `name` one block above the structure block, unchanged.
fn screen(mode: StructureMode, name: &str, size: [i8; 3]) -> SetStructureBlock {
    let [x, y, z] = AT;
    SetStructureBlock {
        pos: Position::new(x, y, z).unwrap(),
        update_type: StructureUpdateType::UpdateData,
        mode,
        name: BoundedString::new(name.to_owned()).unwrap(),
        offset_x: 0,
        offset_y: 2,
        offset_z: 0,
        size_x: size[0],
        size_y: size[1],
        size_z: size[2],
        mirror: Mirror::None,
        rotation: Rotation::None,
        data: BoundedString::new(String::new()).unwrap(),
        integrity: 1.0,
        seed: VarLong(0),
        flags: StructureBlockFlags {
            ignore_entities: true,
            show_air: false,
            show_bounding_box: true,
            strict: false,
        },
    }
}

async fn press(
    client: &mut TestClient,
    update_type: StructureUpdateType,
    screen: &SetStructureBlock,
) -> Vec<Seen> {
    let screen = SetStructureBlock {
        update_type,
        ..screen.clone()
    };
    client.set_structure_block(&screen).await.unwrap();
    seen(client, 800).await
}

fn said(key: &str, name: &str) -> Vec<Seen> {
    vec![message(&format!("structure_block.{key}({name})"))]
}

/// The blocks at `AT + [0, 2, 0]` and at `from` there.
fn loaded(client: &TestClient, from: [i32; 3]) -> [Option<u32>; 2] {
    let [x, y, z] = [AT[0], AT[1] + 2, AT[2]];
    [
        client.block_at(x, y, z),
        client.block_at(x + from[0], y + from[1], z + from[2]),
    ]
}

#[tokio::test]
async fn a_load_shows_the_size_first_and_then_places_the_structure() {
    let (instance, mut ann, _) = placed("structure-load").await;
    let mut bob = joined(&instance, "Bob").await;
    let air = state_of("air");

    let unsized_screen = screen(StructureMode::Load, "acme:pair", [0; 3]);
    let got = press(&mut ann, StructureUpdateType::LoadArea, &unsized_screen).await;
    assert_eq!(got, said("load_prepare", "acme:pair"));
    assert_eq!(loaded(&ann, [1, 0, 0]), [air, air]);

    let sized = screen(StructureMode::Load, "acme:pair", [2, 1, 1]);
    press(&mut bob, StructureUpdateType::LoadArea, &sized).await;
    seen(&mut ann, 200).await;
    assert_eq!(loaded(&ann, [1, 0, 0]), [air, air], "Bob is no operator");

    let got = press(&mut ann, StructureUpdateType::LoadArea, &sized).await;
    assert_eq!(got, said("load_success", "acme:pair"));
    let stairs = state_of("oak_stairs[facing=east]");
    assert_eq!(loaded(&ann, [1, 0, 0]), [stairs, state_of("stone")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_placed_block_joins_the_blocks_around_it() {
    let (instance, mut ann, folder) = placed("structure-join").await;
    let fence = Structure {
        size: [1, 1, 1],
        entities: Vec::new(),
        blocks: vec![block([0, 0, 0], "oak_fence", &[])],
    };
    write_structure(&file(&folder, "fence"), &fence, 1).unwrap();
    let pair_screen = screen(StructureMode::Load, "acme:pair", [2, 1, 1]);
    press(&mut ann, StructureUpdateType::LoadArea, &pair_screen).await;

    // Two blocks east of the origin, so right of the stone.
    let east = SetStructureBlock {
        offset_x: 2,
        ..screen(StructureMode::Load, "acme:fence", [1, 1, 1])
    };
    press(&mut ann, StructureUpdateType::LoadArea, &east).await;
    let joined = state_of("oak_fence[west=true]");
    assert_eq!(ann.block_at(AT[0] + 2, AT[1] + 2, AT[2]), joined);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_load_flips_and_then_turns_the_structure() {
    let (instance, mut ann, _) = placed("structure-turn").await;
    let turned = SetStructureBlock {
        mirror: Mirror::FrontBack,
        rotation: Rotation::Clockwise90,
        ..screen(StructureMode::Load, "acme:pair", [2, 1, 1])
    };

    let none = SetStructureBlock {
        integrity: 0.0,
        ..turned.clone()
    };
    let got = press(&mut ann, StructureUpdateType::LoadArea, &none).await;
    assert_eq!(got, said("load_success", "acme:pair"));
    assert_eq!(loaded(&ann, [0, 0, -1]), [state_of("air"); 2]);

    press(&mut ann, StructureUpdateType::LoadArea, &turned).await;
    let stairs = state_of("oak_stairs[facing=north]");
    assert_eq!(loaded(&ann, [0, 0, -1]), [stairs, state_of("stone")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_save_writes_the_box_with_its_air() {
    let (instance, mut ann, folder) = placed("structure-save").await;
    let pair_screen = screen(StructureMode::Load, "acme:pair", [2, 1, 1]);
    press(&mut ann, StructureUpdateType::LoadArea, &pair_screen).await;

    let save = screen(StructureMode::Save, "acme:box", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::SaveArea, &save).await;
    assert_eq!(got, said("save_success", "acme:box"));
    let saved = read_structure(&file(&folder, "box")).unwrap();
    assert_eq!(saved.size, [3, 1, 1]);
    // Whole blocks first, as vanilla writes them.
    let names: Vec<&str> = saved.blocks.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(
        names,
        ["minecraft:stone", "minecraft:oak_stairs", "minecraft:air"]
    );

    // A block in another mode does not save, and a name that leaves the folder is none.
    let load = screen(StructureMode::Load, "acme:other", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::SaveArea, &load).await;
    assert_eq!(got, said("save_failure", "acme:other"));
    let escape = screen(StructureMode::Save, "acme:../other", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::SaveArea, &escape).await;
    assert_eq!(got, said("invalid_structure_name", "acme:../other"));
    let missing = screen(StructureMode::Load, "acme:missing", [3, 1, 1]);
    let got = press(&mut ann, StructureUpdateType::LoadArea, &missing).await;
    assert_eq!(got, said("load_not_found", "acme:missing"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_corner_of_the_same_name_gives_the_size() {
    let (instance, mut ann, _) = placed("structure-detect").await;
    place(&mut ann, "stone", [3, 62, 4], 2).await;
    place(&mut ann, "stone", [3, 63, 4], 3).await;
    place(&mut ann, "structure_block", [3, 64, 4], 4).await;
    seen(&mut ann, 600).await;

    let save = screen(StructureMode::Save, "acme:box", [0; 3]);
    let got = press(&mut ann, StructureUpdateType::ScanArea, &save).await;
    assert_eq!(got, said("size_failure", "acme:box"));

    let corner = SetStructureBlock {
        pos: Position::new(3, 65, 4).unwrap(),
        ..screen(StructureMode::Corner, "acme:box", [0; 3])
    };
    press(&mut ann, StructureUpdateType::UpdateData, &corner).await;
    let got = press(&mut ann, StructureUpdateType::ScanArea, &save).await;
    assert_eq!(got, said("size_success", "acme:box"));
    let (_, nbt) = ann.block_entity_at(AT[0], AT[1], AT[2]).unwrap();
    let Some(Nbt::Compound(data)) = nbt else {
        panic!("{nbt:?}");
    };
    for key in ["posX", "posY", "posZ", "sizeX", "sizeY", "sizeZ"] {
        assert_eq!(data.get(key), Some(&Nbt::Int(1)), "{key}");
    }
    instance.shutdown().await;
}

/// Where a redstone block gives the structure block its signal.
const POWER: [i32; 3] = [0, 63, 2];

/// Sets `update` on the block, then powers it from the west.
async fn powered(ann: &mut TestClient, update: &SetStructureBlock) -> Vec<Seen> {
    press(ann, StructureUpdateType::UpdateData, update).await;
    place(ann, "redstone_block", [0, 62, 2], 2).await;
    seen(ann, 800).await
}

#[tokio::test]
async fn a_signal_presses_the_load_button_once() {
    let (instance, mut ann, _) = placed("structure-signal").await;
    // Vanilla places whatever size the block shows.
    powered(&mut ann, &screen(StructureMode::Load, "acme:pair", [0; 3])).await;
    let stairs = state_of("oak_stairs[facing=east]");
    assert_eq!(loaded(&ann, [1, 0, 0]), [stairs, state_of("stone")]);

    // Still powered: another change next to it does not load again.
    let [x, y, z] = [AT[0], AT[1] + 2, AT[2]];
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [x, y, z], 9).await;
    place(&mut ann, "stone", [1, 62, 3], 1).await;
    seen(&mut ann, 800).await;
    assert_eq!(ann.block_at(x, y, z), state_of("air"));

    // Off and on again, it does.
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, POWER, 10).await;
    seen(&mut ann, 600).await;
    place(&mut ann, "redstone_block", [0, 62, 2], 3).await;
    seen(&mut ann, 800).await;
    assert_eq!(ann.block_at(x, y, z), stairs);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_signal_saves_without_writing_a_file() {
    let (instance, mut ann, folder) = placed("structure-signal-save").await;
    powered(
        &mut ann,
        &screen(StructureMode::Save, "acme:box", [1, 1, 1]),
    )
    .await;
    assert!(!file(&folder, "box").exists());
    let load = screen(StructureMode::Load, "acme:box", [1, 1, 1]);
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, POWER, 10).await;
    seen(&mut ann, 600).await;
    let got = press(&mut ann, StructureUpdateType::LoadArea, &load).await;
    assert_eq!(got, said("load_success", "acme:box"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_strict_load_leaves_sand_and_water_where_they_were_saved() {
    let (instance, mut ann, folder) = placed("structure-strict").await;
    let loose = Structure {
        size: [2, 1, 1],
        blocks: vec![
            block([0, 0, 0], "sand", &[]),
            block([1, 0, 0], "water", &[("level", "0")]),
        ],
        entities: Vec::new(),
    };
    write_structure(&file(&folder, "loose"), &loose, 1).unwrap();
    let mut strict = screen(StructureMode::Load, "acme:loose", [2, 1, 1]);
    strict.flags.strict = true;
    press(&mut ann, StructureUpdateType::LoadArea, &strict).await;
    seen(&mut ann, 1500).await;
    let sand = state_of("sand");
    assert_eq!(loaded(&ann, [1, 0, 0]), [sand, state_of("water[level=0]")]);
    let [x, y, z] = [AT[0] + 1, AT[1] + 1, AT[2]];
    assert_eq!(ann.block_at(x, y, z), state_of("air"), "no water flowed");

    strict.flags.strict = false;
    press(&mut ann, StructureUpdateType::LoadArea, &strict).await;
    seen(&mut ann, 1500).await;
    assert_ne!(loaded(&ann, [1, 0, 0])[0], sand, "the sand fell");
    instance.shutdown().await;
}

/// The position, yaw and face data of the entities that `client` shows of these types.
fn hung(client: &TestClient) -> Vec<((f64, f64, f64), f32, i32)> {
    let mut all: Vec<_> = client
        .entities()
        .map(|e| (e.position, e.yaw, e.data))
        .collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    all
}

#[tokio::test]
async fn a_save_keeps_entities_and_a_load_places_them_turned() {
    let (instance, mut ann, folder) = placed("structure-entities").await;
    place(&mut ann, "stone", [2, 62, 2], 2).await;
    ann.set_creative_slot(36, item("armor_stand"))
        .await
        .unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::Up, 3).await.unwrap();
    ann.set_creative_slot(36, item("item_frame")).await.unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::South, 4)
        .await
        .unwrap();
    seen(&mut ann, 600).await;
    let before = hung(&ann);
    assert_eq!(before.len(), 2);

    // The box holds the stone, the stand above it and the frame on its south side.
    let ignoring = SetStructureBlock {
        offset_x: 1,
        offset_y: 0,
        ..screen(StructureMode::Save, "acme:stand", [1, 2, 2])
    };
    press(&mut ann, StructureUpdateType::SaveArea, &ignoring).await;
    let ignored = read_structure(&file(&folder, "stand")).unwrap();
    assert_eq!(ignored.entities, []);
    let mut keeping = ignoring;
    keeping.flags.ignore_entities = false;
    press(&mut ann, StructureUpdateType::SaveArea, &keeping).await;
    let saved = read_structure(&file(&folder, "stand")).unwrap();
    let mut blocks: Vec<[i32; 3]> = saved.entities.iter().map(|e| e.block).collect();
    blocks.sort_unstable();
    assert_eq!(blocks, [[0, 0, 1], [0, 1, 0]]);

    // Turned a quarter around the origin [6, 63, 2], south of the stone becomes west.
    let mut load = screen(StructureMode::Load, "acme:stand", [1, 2, 2]);
    (load.offset_x, load.offset_y) = (5, 0);
    load.rotation = Rotation::Clockwise90;
    load.flags.ignore_entities = false;
    press(&mut ann, StructureUpdateType::LoadArea, &load).await;
    let mut new = hung(&ann);
    new.retain(|e| !before.contains(e));
    let [(frame, _, face), (stand, yaw, _)] = new[..] else {
        panic!("{new:?}");
    };
    assert_eq!(stand, (6.5, 64.0, 2.5));
    let (_, old_yaw, _) = before[1];
    assert!(((yaw - old_yaw).rem_euclid(360.0) - 90.0).abs() < 2.0);
    assert_eq!((frame.0.floor(), frame.2.floor(), face), (5.0, 2.0, 4));
    instance.shutdown().await;
}
