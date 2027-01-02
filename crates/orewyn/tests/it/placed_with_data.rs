//! A plugin places a falling block, primed TNT, a loose item and an experience orb with the
//! data that vanilla saves for them (issue 3619).

use crate::common;
use crate::common::clock;
use crate::common::clock::count_ticks;
use crate::placed_entities::shown;
use crate::schematic_entities::{left, paster};
use common::answers::heard;
use common::building::{joined, providers, world};
use common::plugins;
use common::worlds::{entity_kind, seen};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::ShownEntity;
use orewyn_shared::nbt::{Compound, Tag, write_unnamed};
use orewyn_shared::schematic::{Entity, Schematic};
use std::time::Duration;

pub(crate) fn compound<const N: usize>(fields: [(&str, Tag); N]) -> Compound {
    fields.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

pub(crate) fn entity(id: &str, pos: [f64; 3], data: &Compound) -> Entity {
    Entity {
        pos: pos.into(),
        id: id.to_owned(),
        data: write_unnamed(data),
    }
}

pub(crate) fn text(value: &str) -> Tag {
    Tag::String(value.to_owned())
}

/// The bytes of a schematic that holds `entities` and no blocks of note.
pub(crate) fn schematic(entities: Vec<Entity>) -> Vec<u8> {
    let mut schematic = Schematic::from_fn([1, 1, 1], 0, |_, _, _| "minecraft:air").unwrap();
    schematic.entities = entities;
    schematic.write().unwrap()
}

pub(crate) async fn start(config: &Config) -> Instance {
    Instance::start_full(config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap()
}

/// The four, far enough from the player that nothing is taken. What would fall or explode
/// has no gravity and a long fuse.
fn four() -> Vec<Entity> {
    let still = || Tag::Byte(1);
    let emeralds = compound([("id", text("minecraft:emerald")), ("count", Tag::Int(3))]);
    vec![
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
        entity(
            "minecraft:item",
            [4.5, 0.0, 0.75],
            &compound([
                ("Item", Tag::Compound(emeralds)),
                ("Age", Tag::Short(100)),
                ("PickupDelay", Tag::Short(40)),
                ("Owner", Tag::IntArray(vec![1, 2, 3, 4])),
            ]),
        ),
        entity(
            "minecraft:experience_orb",
            [6.5, 0.0, 0.5],
            &compound([("Value", Tag::Short(5))]),
        ),
    ]
}

fn placed(all: &[ShownEntity]) -> Vec<(i32, (f64, f64, f64))> {
    let mut all: Vec<_> = all.iter().map(|e| (e.kind, e.position)).collect();
    all.sort_by_key(|&(kind, _)| kind);
    all
}

fn expected() -> Vec<(i32, (f64, f64, f64))> {
    let mut all = [
        ("falling_block", (10.25, 66.0, 1.5)),
        ("tnt", (12.5, 66.5, 1.5)),
        ("item", (14.5, 63.0, 1.75)),
        ("experience_orb", (16.5, 63.0, 1.5)),
    ]
    .map(|(name, at)| (entity_kind(name), at));
    all.sort_by_key(|&(kind, _)| kind);
    all.to_vec()
}

#[tokio::test]
async fn the_four_appear_where_they_are_put_outlive_a_restart_and_go_by_their_tag() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let saved = tmp.path().join("world");
    let dir = paster(&schematic(four()));
    let config = plugins::config(&dir, &world("creative", 0.5, Some(&saved)));

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste tagged").await.unwrap();
    assert_eq!(placed(&shown(&mut ann, 4).await), expected());
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    assert_eq!(placed(&shown(&mut ann, 4).await), expected());
    ann.say("undo").await.unwrap();
    assert!(left(&mut ann, 0).await.is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_falling_block_lands_with_its_block_entity() {
    common::logs::capture();
    let messages = Tag::List(vec![text("Post"), text(""), text(""), text("")]);
    let front = compound([("messages", messages)]);
    let sign = compound([("front_text", Tag::Compound(front))]);
    let falling = entity(
        "minecraft:falling_block",
        [0.5, 2.0, 0.5],
        &compound([
            ("BlockState", text("minecraft:oak_sign")),
            ("TileEntityData", Tag::Compound(sign)),
        ]),
    );
    let dir = paster(&schematic(vec![falling]));
    let instance = start(&plugins::config(&dir, &world("creative", 0.5, None))).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();

    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        let sign = ann.block_entity_at(10, 63, 1).and_then(|(_, data)| data);
        if sign
            .as_ref()
            .is_some_and(|s| format!("{s:?}").contains("Post"))
        {
            break;
        }
        assert!(
            clock::now() < deadline,
            "{sign:?} {:#?}",
            common::logs::lines()
        );
        seen(&mut ann, 100).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn data_that_cannot_be_placed_is_refused_with_a_reason() {
    common::logs::capture();
    let nothing = entity("minecraft:item", [4.5, 0.0, 0.5], &compound([]));
    let dir = paster(&schematic(vec![nothing]));
    let instance = start(&plugins::config(&dir, &world("creative", 0.5, None))).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.say("paste").await.unwrap();

    // The test plugin tells the player why the call failed.
    heard(&mut ann, "the data of a `minecraft:item` cannot be placed").await;
    instance.shutdown().await;
}
