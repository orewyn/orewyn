//! A plugin reads and changes the data of armour stands, item frames and boats, which the
//! players see and which is saved.

use std::collections::BTreeMap;

use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, InteractionHand, ItemStack};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{ShownEntity, TestClient};

use super::{read, start};
use crate::common::building::{HOTBAR, item, joined, place};
use crate::common::plugins;
use crate::common::worlds::{entity_kind, seen};
use crate::placed_entities::put;

const FLAGS: u8 = 0;
const NAME: u8 = 2;
const FRAME_ITEM: u8 = 9;
const STAND_FLAGS: u8 = 15;
const HEAD: u8 = 16;

/// Reads on until `ann` is shown an entity of the type `kind` that `due` accepts.
async fn shows(ann: &mut TestClient, kind: &str, due: impl Fn(&ShownEntity) -> bool) {
    let wanted = entity_kind(kind);
    for _ in 0..300 {
        if ann.entities().any(|e| e.kind == wanted && due(e)) {
            return;
        }
        seen(ann, 100).await;
    }
    let all: BTreeMap<_, _> = ann.entities().map(|e| (e.kind, e)).collect();
    panic!("no {kind} as expected: {all:#?}");
}

fn invisible(e: &ShownEntity) -> bool {
    matches!(e.metadata.get(&FLAGS), Some(EntityDataValue::Byte { value }) if value & 0x20 != 0)
}

fn small(e: &ShownEntity) -> bool {
    matches!(e.metadata.get(&STAND_FLAGS), Some(EntityDataValue::Byte { value }) if value & 1 != 0)
}

fn named(e: &ShownEntity) -> bool {
    matches!(
        e.metadata.get(&NAME),
        Some(EntityDataValue::OptionalComponent { value: Some(_) })
    )
}

fn headed(e: &ShownEntity, turned: f32) -> bool {
    matches!(
        e.metadata.get(&HEAD),
        Some(EntityDataValue::Rotations { value }) if (value.x - turned).abs() < 0.5
    )
}

fn holds(e: &ShownEntity) -> bool {
    matches!(
        e.metadata.get(&FRAME_ITEM),
        Some(EntityDataValue::ItemStack {
            value: ItemStack::Stack { .. }
        })
    )
}

async fn run(ann: &mut TestClient, line: &str) {
    ann.command(line).await.unwrap();
}

#[tokio::test]
async fn a_plugin_changes_the_data_of_an_armour_stand_a_frame_and_a_boat() {
    let dir = plugins::package_of("orewyn_test_nbt_data");
    let world = dir.path.join("world");
    // Ann is an operator, which the commands of the test plugin ask for.
    let ops = format!(
        r#"[{{"uuid":"{}","name":"Ann","level":4}}]"#,
        offline_uuid("Ann")
    );
    std::fs::write(world.with_file_name("ops.json"), ops).unwrap();
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "stone", [-2, 62, 2], 1).await;
    put(&mut ann, "armor_stand", [2, 62, 1], BlockFace::Up, 2).await;
    put(&mut ann, "item_frame", [-2, 63, 2], BlockFace::North, 3).await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (90.0, 45.0), 4)
        .await
        .unwrap();
    shows(&mut ann, "armor_stand", |_| true).await;
    shows(&mut ann, "oak_boat", |_| true).await;
    shows(&mut ann, "item_frame", |_| true).await;

    // The stand: get, then merge, and see it.
    let stand = "@e[type=armor_stand,limit=1]";
    read(
        &mut ann,
        &format!("nbt-get {stand} Pos[0]"),
        "Pos[0]: [Double(2.5)]",
    )
    .await;
    let change = "{Invisible:1b,Small:1b,CustomName:'Bo',Pose:{Head:[30f,0f,0f]},\
                  equipment:{head:{id:'minecraft:stone',count:1}}}";
    run(&mut ann, &format!("nbt-merge {stand} {change}")).await;
    shows(&mut ann, "armor_stand", |e| {
        invisible(e) && small(e) && named(e) && headed(e, 30.0)
    })
    .await;
    // What is taken away shows as the default, and a move is seen.
    run(&mut ann, &format!("nbt-remove {stand} Pose")).await;
    run(&mut ann, &format!("nbt-merge {stand} {{Invisible:0b}}")).await;
    run(&mut ann, &format!("nbt-set {stand} Pos[0] 20.5d")).await;
    shows(&mut ann, "armor_stand", |e| {
        !invisible(e) && headed(e, 0.0) && (e.position.0 - 20.5).abs() < 0.01
    })
    .await;

    // The frame takes an item.
    let frame = "@e[type=item_frame,limit=1]";
    run(
        &mut ann,
        &format!("nbt-merge {frame} {{Item:{{id:'minecraft:stone',count:1}}}}"),
    )
    .await;
    shows(&mut ann, "item_frame", holds).await;

    // The boat: get, then merge, and see it.
    let boat = "@e[type=oak_boat,limit=1]";
    read(&mut ann, &format!("nbt-get {boat} Glowing"), "Glowing: []").await;
    run(
        &mut ann,
        &format!("nbt-merge {boat} {{CustomName:'Ed',note:'kept'}}"),
    )
    .await;
    run(&mut ann, &format!("nbt-set {boat} Pos[0] 6.5d")).await;
    shows(&mut ann, "oak_boat", |e| {
        named(e) && (e.position.0 - 6.5).abs() < 0.01
    })
    .await;
    drop(ann);
    instance.shutdown().await;

    // All of it is saved.
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    shows(&mut ann, "armor_stand", |e| {
        small(e) && named(e) && (e.position.0 - 20.5).abs() < 0.01
    })
    .await;
    shows(&mut ann, "item_frame", holds).await;
    shows(&mut ann, "oak_boat", named).await;
    read(
        &mut ann,
        "nbt-get @e[type=oak_boat,limit=1] note",
        r#"note: [String("kept")]"#,
    )
    .await;
    instance.shutdown().await;
}
