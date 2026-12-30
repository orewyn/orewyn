//! Pools of a data pack, which grow what a structure block saved.

use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::serverbound::{
    JigsawGenerate, SetStructureBlock,
};
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, StructureMode, StructureUpdateType,
};
use orewyn::tools::testclient::protocol::{Position, VarInt};

use super::set_at;
use crate::common::building::{handled, item, joined, place, registry_id, start, state_of, world};
use crate::common::folders::pack_meta;
use crate::common::lists::Lists;
use crate::common::worlds::seen_until;
use crate::structure_blocks::{pressed, screen};

/// A file of the data pack of `folder`.
fn packed(folder: &Path, entry: &str, json: &str) {
    let file = folder.join("datapacks/acme/data/acme").join(entry);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, json).unwrap();
}

/// A world with Ann, where the structure block has saved `acme:house`: a gold block with a
/// jigsaw to its east, and if `framed` an item frame on its south side. The pool
/// `acme:houses` places it and turns its gold into diamond.
async fn house(name: &str, framed: bool) -> (Instance, TestClient, Lists) {
    let pid = std::process::id();
    let folder = std::env::temp_dir().join(format!("orewyn-{name}-{pid}"));
    let _ = std::fs::remove_dir_all(&folder);
    // Packs are found at the start; their files are read at each press.
    pack_meta(&folder, "acme");
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, Some(&folder));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    place(&mut ann, "gold_block", [3, 62, 2], 2).await;
    place(&mut ann, "jigsaw", [4, 62, 2], 3).await;
    handled(&mut ann).await;
    if framed {
        ann.set_creative_slot(36, item("item_frame")).await.unwrap();
        ann.use_item_on([3, 63, 2], BlockFace::South, 5)
            .await
            .unwrap();
        handled(&mut ann).await;
        let frame = registry_id("entity_type", "item_frame");
        seen_until(&mut ann, |c, _| c.entities().any(|e| e.kind == frame)).await;
    }
    let door = Position::new(4, 63, 2).unwrap();
    let empty = "minecraft:empty";
    set_at(&mut ann, door, "acme:door", empty, empty).await;
    let mut save = SetStructureBlock {
        offset_x: 2,
        offset_y: 0,
        ..screen(
            StructureMode::Save,
            "acme:house",
            [2, 1, if framed { 2 } else { 1 }],
        )
    };
    save.flags.ignore_entities = false;
    pressed(&mut ann, StructureUpdateType::SaveArea, &save).await;
    packed(
        &folder,
        "worldgen/processor_list/gild.json",
        r#"{"processors": [{"processor_type": "minecraft:rule", "rules": [{
            "input_predicate": {"predicate_type": "minecraft:block_match",
                "block": "minecraft:gold_block"},
            "location_predicate": {"predicate_type": "minecraft:always_true"},
            "output_state": {"Name": "minecraft:diamond_block"}}]}]}"#,
    );
    packed(
        &folder,
        "worldgen/template_pool/houses.json",
        r#"{"fallback": "minecraft:empty", "elements": [{"weight": 1, "element": {
            "element_type": "minecraft:single_pool_element", "location": "acme:house",
            "processors": "acme:gild", "projection": "rigid"}}]}"#,
    );
    (instance, ann, lists)
}

/// Places a jigsaw block at `[1, 63, 4]` and generates a house from it.
async fn generate_house(ann: &mut TestClient) {
    place(ann, "jigsaw", [1, 62, 4], 4).await;
    handled(ann).await;
    let pos = Position::new(1, 63, 4).unwrap();
    set_at(ann, pos, "acme:start", "acme:houses", "acme:door").await;
    let press = JigsawGenerate {
        pos,
        levels: VarInt(1),
        keep_jigsaws: false,
    };
    ann.send_packet(&press).await.unwrap();
    handled(ann).await;
    seen_until(ann, |c, _| !diamonds(c).is_empty()).await;
}

/// The diamond blocks beside the pressed jigsaw block.
fn diamonds(ann: &TestClient) -> Vec<[i32; 2]> {
    let diamond = state_of("diamond_block");
    let beside = [[0, 4], [2, 4], [1, 3], [1, 5]].into_iter();
    beside
        .filter(|[x, z]| ann.block_at(*x, 63, *z) == diamond)
        .collect()
}

#[tokio::test]
async fn a_pool_of_a_data_pack_grows_a_structure_that_a_structure_block_saved() {
    let (instance, mut ann, _lists) = house("jigsaw-pack", false).await;
    generate_house(&mut ann).await;
    // The saved jigsaw lands on the pressed one, and the gold beside it, by the turn.
    assert_eq!(ann.block_at(1, 63, 4), state_of("stone"));
    assert_eq!(diamonds(&ann).len(), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_frame_of_a_turned_piece_hangs_on_the_block_that_it_was_saved_on() {
    let (instance, mut ann, _lists) = house("jigsaw-frame", true).await;
    generate_house(&mut ann).await;
    let [[x, z]] = diamonds(&ann)[..] else {
        panic!("one house");
    };
    let frame = registry_id("entity_type", "item_frame");
    let saved = (3.0, 63.0, 3.0);
    let new = |c: &TestClient| c.entities().any(|e| e.kind == frame && e.position != saved);
    seen_until(&mut ann, |c, _| new(c)).await;
    let built: Vec<_> = ann
        .entities()
        .filter(|e| e.kind == frame && e.position != saved)
        .collect();
    let [built] = built[..] else {
        panic!("one new frame: {built:?}");
    };
    // The data of a frame is its face: north, south, west and east are 2 to 5.
    let out = match built.data {
        2 => (0, -1),
        3 => (0, 1),
        4 => (-1, 0),
        _ => (1, 0),
    };
    let on = (
        built.position.0 - f64::from(out.0),
        built.position.2 - f64::from(out.1),
    );
    assert_eq!(on, (f64::from(x), f64::from(z)), "face {}", built.data);
    instance.shutdown().await;
}
