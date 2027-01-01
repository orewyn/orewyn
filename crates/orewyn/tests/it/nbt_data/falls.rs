//! A plugin reads and changes the data of a falling block and of primed TNT, which the
//! players see and which is saved.

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn_shared::nbt::Tag;

use super::{read, start};
use crate::common::building::{joined, state_of};
use crate::common::plugins;
use crate::common::worlds::{entity_kind, seen};
use crate::placed_with_data::{compound, entity, schematic, text};
use crate::schematic_entities::pasting;

const NAME: u8 = 2;
const FUSE: u8 = 8;

/// Reads on until `ann` is shown an entity of the type `kind` that `due` accepts.
async fn shows(
    ann: &mut TestClient,
    kind: &str,
    due: impl Fn(i32, (f64, f64, f64), Option<i32>, bool) -> bool,
) {
    let wanted = entity_kind(kind);
    for _ in 0..300 {
        let found = ann.entities().any(|e| {
            let fuse = match e.metadata.get(&FUSE) {
                Some(EntityDataValue::Int { value }) => Some(value.0),
                _ => None,
            };
            let named = matches!(
                e.metadata.get(&NAME),
                Some(EntityDataValue::OptionalComponent { value: Some(_) })
            );
            e.kind == wanted && due(e.data, e.position, fuse, named)
        });
        if found {
            return;
        }
        seen(ann, 100).await;
    }
    let all: Vec<_> = ann.entities().collect();
    panic!("no {kind} as expected: {all:#?}");
}

/// A falling block and primed TNT for a plugin to place: neither has gravity, and the TNT
/// has a long fuse.
fn in_the_air() -> Vec<u8> {
    let still = || Tag::Byte(1);
    schematic(vec![
        entity(
            "minecraft:falling_block",
            [0.25, 3.0, 0.5],
            &compound([
                ("BlockState", text("minecraft:sand")),
                ("NoGravity", still()),
            ]),
        ),
        entity(
            "minecraft:tnt",
            [2.5, 3.5, 0.5],
            &compound([("fuse", Tag::Short(30_000)), ("NoGravity", still())]),
        ),
    ])
}

#[tokio::test]
async fn a_plugin_changes_the_data_of_a_falling_block_and_of_primed_tnt() {
    let packages = plugins::packages_of(&["orewyn_test_templates", "orewyn_test_nbt_data"]);
    let dir = pasting(packages, &in_the_air());
    let world = dir.path.join("world");
    // Ann is an operator, which the commands of the test plugin ask for.
    let ops = format!(
        r#"[{{"uuid":"{}","name":"Ann","level":4}}]"#,
        offline_uuid("Ann")
    );
    std::fs::write(world.with_file_name("ops.json"), ops).unwrap();
    let gravel = i32::try_from(state_of("gravel").unwrap()).unwrap();

    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();
    shows(&mut ann, "falling_block", |_, _, _, _| true).await;
    shows(&mut ann, "tnt", |_, _, _, _| true).await;

    let block = "@e[type=falling_block,limit=1]";
    read(
        &mut ann,
        &format!("nbt-get {block} BlockState"),
        r#"BlockState: [String("minecraft:sand")]"#,
    )
    .await;
    let change = "{BlockState:'minecraft:gravel',CustomName:'Bo',note:'kept'}";
    ann.command(&format!("nbt-merge {block} {change}"))
        .await
        .unwrap();
    shows(&mut ann, "falling_block", |state, _, _, named| {
        state == gravel && named
    })
    .await;
    ann.command(&format!("nbt-set {block} Pos[0] 20.5d"))
        .await
        .unwrap();
    shows(&mut ann, "falling_block", |_, at, _, _| {
        (at.0 - 20.5).abs() < 0.01
    })
    .await;

    let tnt = "@e[type=tnt,limit=1]";
    read(
        &mut ann,
        &format!("nbt-get {tnt} NoGravity"),
        "NoGravity: [Byte(1)]",
    )
    .await;
    ann.command(&format!("nbt-merge {tnt} {{fuse:20000s,note:'lit'}}"))
        .await
        .unwrap();
    shows(&mut ann, "tnt", |_, _, fuse, _| {
        fuse.is_some_and(|f| f <= 20_000)
    })
    .await;
    drop(ann);
    instance.shutdown().await;

    // All of it is saved.
    let instance = start(&dir, &world).await;
    let mut ann = joined(&instance, "Ann").await;
    shows(&mut ann, "falling_block", |state, at, _, named| {
        state == gravel && named && (at.0 - 20.5).abs() < 0.01
    })
    .await;
    shows(&mut ann, "tnt", |_, _, fuse, _| {
        fuse.is_some_and(|f| f <= 20_000)
    })
    .await;
    for (who, note) in [(block, "kept"), (tnt, "lit")] {
        read(
            &mut ann,
            &format!("nbt-get {who} note"),
            &format!(r#"note: [String("{note}")]"#),
        )
        .await;
    }
    instance.shutdown().await;
}
