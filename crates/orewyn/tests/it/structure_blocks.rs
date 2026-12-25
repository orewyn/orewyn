//! Structure blocks: an operator loads a structure turned and flipped, saves a box, and
//! detects its size from corner blocks.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::{Path, PathBuf};

use crate::common;

mod others;
mod signals;

use common::building::{joined, place, start, state_of, world};
use common::lists::Lists;
use common::worlds::{message, seen};
use orewyn::instance::Instance;
use orewyn::model::{Structure, StructureBlock};
use orewyn::storage::anvil::{read_structure, write_structure};
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{
    Mirror, Rotation, StructureBlockFlags, StructureMode, StructureUpdateType,
};
use orewyn::tools::testclient::protocol::{BoundedString, Nbt, Position, VarLong};
use orewyn::tools::testclient::{Seen, TestClient};

/// The structure block that loads and saves, above the block of `[1, 62, 2]`.
pub(crate) const AT: [i32; 3] = [1, 63, 2];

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

pub(crate) fn file(folder: &Path, name: &str) -> PathBuf {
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
pub(crate) fn screen(mode: StructureMode, name: &str, size: [i8; 3]) -> SetStructureBlock {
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

pub(crate) async fn press(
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
