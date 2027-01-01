//! What a redstone signal, a strict load and the entities of a box do.

use std::collections::BTreeSet;

use orewyn::model::{Structure, StructureEntity};
use orewyn::storage::anvil::{read_structure, write_structure};
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetStructureBlock;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, PlayerActionKind, Rotation, StructureMode, StructureUpdateType,
};
use orewyn::wire::{Encode as _, Nbt, NbtCompound, NbtList};

use super::{AT, block, file, loaded, placed, pressed, said, screen};
use crate::common::building::{dig, handled, item, passes, place, state_of};
use crate::common::scene;
use crate::common::worlds::{seen_for_ticks, seen_until, stays};

/// Where a redstone block gives the structure block its signal.
const POWER: [i32; 3] = [0, 63, 2];

/// Sets `update` on the block, then powers it from the west.
async fn powered(ann: &mut TestClient, update: &SetStructureBlock) {
    pressed(ann, StructureUpdateType::UpdateData, update).await;
    place(ann, "redstone_block", [0, 62, 2], 2).await;
    // The block says that it has its signal, and has pressed its button with it.
    seen_until(ann, |c, _| has_signal(c)).await;
}

fn has_signal(client: &TestClient) -> bool {
    let data = client.block_entity_at(AT[0], AT[1], AT[2]);
    let Some((_, Some(Nbt::Compound(data)))) = data else {
        return false;
    };
    let on = Nbt::Byte(1);
    data.get("powered") == Some(&on)
}

#[tokio::test]
async fn a_signal_presses_the_load_button_once() {
    let (instance, mut ann, _) = placed("structure-signal").await;
    // Vanilla places whatever size the block shows.
    powered(&mut ann, &screen(StructureMode::Load, "acme:pair", [0; 3])).await;
    let stairs = state_of("oak_stairs[facing=east]");
    let want = [stairs, state_of("stone")];
    seen_until(&mut ann, |c, _| loaded(c, [1, 0, 0]) == want).await;
    assert_eq!(loaded(&ann, [1, 0, 0]), want);

    // Still powered: another change next to it does not load again.
    let [x, y, z] = [AT[0], AT[1] + 2, AT[2]];
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [x, y, z], 9).await;
    place(&mut ann, "stone", [1, 62, 3], 1).await;
    handled(&mut ann).await;
    stays(&mut ann, 800, |c| c.block_at(x, y, z) == state_of("air")).await;

    // Off and on again, it does.
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, POWER, 10).await;
    seen_until(&mut ann, |c, _| !has_signal(c)).await;
    place(&mut ann, "redstone_block", [0, 62, 2], 3).await;
    seen_until(&mut ann, |c, _| c.block_at(x, y, z) == stairs).await;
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
    seen_until(&mut ann, |c, _| !has_signal(c)).await;
    let got = pressed(&mut ann, StructureUpdateType::LoadArea, &load).await;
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
    pressed(&mut ann, StructureUpdateType::LoadArea, &strict).await;
    let sand = state_of("sand");
    assert_eq!(loaded(&ann, [1, 0, 0]), [sand, state_of("water[level=0]")]);
    let [x, y, z] = [AT[0] + 1, AT[1] + 1, AT[2]];
    // Sand falls and water flows within this many ticks.
    seen_for_ticks(&instance, &mut ann, 30).await;
    assert_eq!(loaded(&ann, [1, 0, 0]), [sand, state_of("water[level=0]")]);
    assert_eq!(ann.block_at(x, y, z), state_of("air"), "no water flowed");

    strict.flags.strict = false;
    pressed(&mut ann, StructureUpdateType::LoadArea, &strict).await;
    seen_until(&mut ann, |c, _| loaded(c, [1, 0, 0])[0] != sand).await;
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
    handled(&mut ann).await;
    seen_until(&mut ann, |c, _| hung(c).len() == 2).await;
    let before = hung(&ann);
    assert_eq!(before.len(), 2);

    // The box holds the stone, the stand above it and the frame on its south side.
    let ignoring = SetStructureBlock {
        offset_x: 1,
        offset_y: 0,
        ..screen(StructureMode::Save, "acme:stand", [1, 2, 2])
    };
    pressed(&mut ann, StructureUpdateType::SaveArea, &ignoring).await;
    let ignored = read_structure(&file(&folder, "stand")).unwrap();
    assert_eq!(ignored.entities, []);
    let mut keeping = ignoring;
    keeping.flags.ignore_entities = false;
    pressed(&mut ann, StructureUpdateType::SaveArea, &keeping).await;
    let saved = read_structure(&file(&folder, "stand")).unwrap();
    let mut blocks: Vec<[i32; 3]> = saved.entities.iter().map(|e| e.block).collect();
    blocks.sort_unstable();
    assert_eq!(blocks, [[0, 0, 1], [0, 1, 0]]);

    // Turned a quarter around the origin [6, 63, 2], south of the stone becomes west.
    let mut load = screen(StructureMode::Load, "acme:stand", [1, 2, 2]);
    (load.offset_x, load.offset_y) = (5, 0);
    load.rotation = Rotation::Clockwise90;
    load.flags.ignore_entities = false;
    pressed(&mut ann, StructureUpdateType::LoadArea, &load).await;
    seen_until(&mut ann, |c, _| hung(c).len() == 4).await;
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

/// A structure of one painting of two blocks, facing south, with no UUID, as tools write it.
fn painting() -> Structure {
    let at = [0.0, 0.5, 0.5].map(Nbt::Double).to_vec();
    let mut nbt = Vec::new();
    NbtCompound::default()
        .with("id", Nbt::String("minecraft:painting".to_owned()))
        .with("Pos", Nbt::List(NbtList::new(at).unwrap()))
        .with("block_pos", Nbt::IntArray(vec![0, 0, 0]))
        .with("facing", Nbt::Byte(0))
        .with("variant", Nbt::String("minecraft:pool".to_owned()))
        .encode(&mut nbt);
    Structure {
        size: [1, 1, 1],
        blocks: Vec::new(),
        entities: vec![StructureEntity { block: [0; 3], nbt }],
    }
}

#[tokio::test]
async fn an_entity_without_a_uuid_is_placed_anew_each_time_and_saved_across_chunks() {
    let (instance, mut ann, folder) = placed("structure-painting").await;
    // Both blocks of the painting need one behind them, or it drops at its turn.
    scene::fill(&instance, [15, 65, 1], [16, 65, 1], "stone");
    passes(&mut ann, [16, 65, 1], "stone").await;
    write_structure(&file(&folder, "painting"), &painting(), 1).unwrap();
    // The last block of a chunk: the middle of the painting is in the next one.
    let mut load = screen(StructureMode::Load, "acme:painting", [1, 1, 1]);
    load.offset_x = 14;
    load.flags.ignore_entities = false;
    pressed(&mut ann, StructureUpdateType::LoadArea, &load).await;
    pressed(&mut ann, StructureUpdateType::LoadArea, &load).await;
    seen_until(&mut ann, |c, _| c.entities().count() == 2).await;
    let uuids: BTreeSet<_> = ann.entities().map(|e| format!("{:?}", e.uuid)).collect();
    assert_eq!(uuids.len(), 2, "{uuids:?}");

    let mut save = screen(StructureMode::Save, "acme:edge", [1, 1, 1]);
    save.offset_x = 14;
    save.flags.ignore_entities = false;
    pressed(&mut ann, StructureUpdateType::SaveArea, &save).await;
    let saved = read_structure(&file(&folder, "edge")).unwrap();
    assert_eq!(saved.entities.len(), 2);
    instance.shutdown().await;
}
