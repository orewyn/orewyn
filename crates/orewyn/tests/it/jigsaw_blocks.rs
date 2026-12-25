//! Jigsaw blocks: an operator sets one on its screen and generates from it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use crate::common;
use crate::structure_blocks::{press as press_structure, screen};

use common::building::{joined, place, start, state, state_of, world};
use common::lists::Lists;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::play::serverbound::{
    JigsawGenerate, SetJigsawBlock, SetStructureBlock,
};
use orewyn::tools::testclient::protocol::generated::types::{StructureMode, StructureUpdateType};
use orewyn::tools::testclient::protocol::{BoundedString, Identifier, Nbt, Position, VarInt};

mod mobs;

/// The jigsaw block, above the block of `[1, 62, 2]`; it faces up.
const AT: [i32; 3] = [1, 63, 2];

/// A creative world with Ann, an operator, who has placed a jigsaw block.
async fn placed(name: &str) -> (Instance, TestClient) {
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "jigsaw", [1, 62, 2], 1).await;
    seen(&mut ann, 600).await;
    (instance, ann)
}

fn position() -> Position {
    let [x, y, z] = AT;
    Position::new(x, y, z).unwrap()
}

async fn set(client: &mut TestClient, pool: &str, target: &str) {
    set_at(client, position(), "acme:start", pool, target).await;
}

async fn set_at(client: &mut TestClient, pos: Position, name: &str, pool: &str, target: &str) {
    let text = |v: &str| BoundedString::new(v.to_owned()).unwrap();
    let id = |v: &str| Identifier::new(v).unwrap();
    let screen = SetJigsawBlock {
        pos,
        name: id(name),
        target: id(target),
        pool: id(pool),
        final_state: text("minecraft:stone"),
        joint: text("aligned"),
        selection_priority: VarInt(2),
        placement_priority: VarInt(1),
    };
    client.send_packet(&screen).await.unwrap();
    seen(client, 600).await;
}

async fn generate(client: &mut TestClient, levels: i32, keep_jigsaws: bool) {
    let press = JigsawGenerate {
        pos: position(),
        levels: VarInt(levels),
        keep_jigsaws,
    };
    client.send_packet(&press).await.unwrap();
    seen(client, 1500).await;
}

/// A text of the block entity at `at`.
fn held(client: &TestClient, [x, y, z]: [i32; 3], key: &str) -> Option<String> {
    let (_, nbt) = client.block_entity_at(x, y, z)?;
    match nbt {
        Some(Nbt::Compound(c)) => c.get(key)?.as_str().map(str::to_owned),
        _ => None,
    }
}

/// The blocks that are not air around and above the jigsaw block.
fn built(client: &TestClient) -> usize {
    let air = state("air");
    (-30..30)
        .flat_map(|x| (-30..30).flat_map(move |z| (64..100).map(move |y| [x, y, z])))
        .filter(|[x, y, z]| client.block_at(*x, *y, *z).is_some_and(|s| Some(s) != air))
        .count()
}

#[tokio::test]
async fn a_screen_is_kept_and_generate_places_the_piece() {
    let (instance, mut ann) = placed("jigsaw-piece").await;
    let mut bob = joined(&instance, "Bob").await;
    // A client that loads the chunk sees what a new jigsaw block holds.
    assert_eq!(held(&bob, AT, "pool").as_deref(), Some("minecraft:empty"));
    assert_eq!(held(&bob, AT, "joint").as_deref(), Some("rollable"));

    set(
        &mut bob,
        "minecraft:village/common/well_bottoms",
        "minecraft:bottom",
    )
    .await;
    seen(&mut ann, 200).await;
    assert_eq!(held(&ann, AT, "pool"), None, "Bob is no operator");

    set(
        &mut ann,
        "minecraft:village/common/well_bottoms",
        "minecraft:bottom",
    )
    .await;
    for (key, value) in [
        ("name", "acme:start"),
        ("target", "minecraft:bottom"),
        ("pool", "minecraft:village/common/well_bottoms"),
        ("final_state", "minecraft:stone"),
        ("joint", "aligned"),
    ] {
        assert_eq!(held(&ann, AT, key).as_deref(), Some(value), "{key}");
    }

    generate(&mut bob, 0, false).await;
    seen(&mut ann, 200).await;
    assert_eq!(ann.block_at(1, 64, 2), state("air"), "Bob is no operator");
    assert_eq!(held(&ann, AT, "name").as_deref(), Some("acme:start"));
    instance.shutdown().await;
}

/// The first piece sinks by one below the block in front, as in vanilla, so under a jigsaw
/// that faces up its own jigsaw lands where the block is.
#[tokio::test]
async fn generate_places_the_piece_and_turns_or_keeps_its_jigsaws() {
    let pool = "minecraft:village/common/well_bottoms";
    let (instance, mut ann) = placed("jigsaw-final").await;
    set(&mut ann, pool, "minecraft:bottom").await;
    generate(&mut ann, 0, false).await;
    assert_eq!(ann.block_at(1, 63, 2), state_of("cobblestone"));
    instance.shutdown().await;

    let (instance, mut ann) = placed("jigsaw-keep").await;
    set(&mut ann, pool, "minecraft:bottom").await;
    generate(&mut ann, 0, true).await;
    assert_eq!(held(&ann, AT, "name").as_deref(), Some("minecraft:bottom"));
    instance.shutdown().await;
}

#[tokio::test]
async fn more_levels_grow_more_pieces() {
    let (instance, mut ann) = placed("jigsaw-levels").await;
    let pool = "minecraft:pillager_outpost/base_plates";
    set(&mut ann, pool, "minecraft:plate_entry").await;
    generate(&mut ann, 0, false).await;
    let one = built(&ann);
    set(&mut ann, pool, "minecraft:plate_entry").await;
    generate(&mut ann, 7, false).await;
    let grown = built(&ann);
    assert!(grown > one + 100, "{one} then {grown}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pool_that_the_data_lacks_places_nothing() {
    let (instance, mut ann) = placed("jigsaw-unknown").await;
    for pool in ["minecraft:nothing", "acme:village/common/well_bottoms"] {
        set(&mut ann, pool, "minecraft:bottom").await;
        generate(&mut ann, 3, false).await;
        assert_eq!(built(&ann), 0, "{pool}");
    }
    instance.shutdown().await;
}

/// A file of the data pack of `folder`.
fn packed(folder: &Path, entry: &str, json: &str) {
    let file = folder.join("datapacks/acme/data/acme").join(entry);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, json).unwrap();
}

#[tokio::test]
async fn a_pool_of_a_data_pack_grows_a_structure_that_a_structure_block_saved() {
    let folder = std::env::temp_dir().join(format!("orewyn-jigsaw-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let lists = Lists::new("jigsaw-pack");
    let extra = lists.toml() + &world("creative", 0.5, Some(&folder));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A gold block with a jigsaw to its east, saved by the structure block at `AT`.
    place(&mut ann, "structure_block", [1, 62, 2], 1).await;
    place(&mut ann, "gold_block", [3, 62, 2], 2).await;
    place(&mut ann, "jigsaw", [4, 62, 2], 3).await;
    seen(&mut ann, 600).await;
    let door = Position::new(4, 63, 2).unwrap();
    let empty = "minecraft:empty";
    set_at(&mut ann, door, "acme:door", empty, empty).await;
    let save = SetStructureBlock {
        offset_x: 2,
        offset_y: 0,
        ..screen(StructureMode::Save, "acme:house", [2, 1, 1])
    };
    press_structure(&mut ann, StructureUpdateType::SaveArea, &save).await;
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

    place(&mut ann, "jigsaw", [1, 62, 4], 4).await;
    seen(&mut ann, 600).await;
    let pos = Position::new(1, 63, 4).unwrap();
    set_at(&mut ann, pos, "acme:start", "acme:houses", "acme:door").await;
    let press = JigsawGenerate {
        pos,
        levels: VarInt(1),
        keep_jigsaws: false,
    };
    ann.send_packet(&press).await.unwrap();
    seen(&mut ann, 1500).await;

    // The saved jigsaw lands on the pressed one, and the gold beside it, by the turn.
    assert_eq!(ann.block_at(1, 63, 4), state_of("stone"));
    let beside = [[0, 4], [2, 4], [1, 3], [1, 5]];
    let diamond = state_of("diamond_block");
    let built = beside
        .iter()
        .filter(|[x, z]| ann.block_at(*x, 63, *z) == diamond);
    assert_eq!(built.count(), 1);
    instance.shutdown().await;
}
