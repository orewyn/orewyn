//! What the plugin of a world's mobs (`test:herd`) is told of colours: the mind of a sheep
//! dyes it by its own colour and wool, and a lamb by the colours of its parents.

use crate::common::scene;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::Other;

use crate::mobs_hurt::{next, spawned};
use crate::mobs_provider_looks::started;

/// The index of the colour of a sheep, whose bit 16 says that it is sheared.
const WOOL: u8 = 18;
const RED: i8 = 14;
const BLUE: i8 = 11;
const PURPLE: i8 = 10;
const LIME: i8 = 5;
const SHEARED: i8 = 0x10;

/// Whether the client was told that the mob has `wool`.
fn shows(seen: &[Other], mob: i32, wool: i8) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values }
            if *id == mob && values.contains(&(WOOL, EntityDataValue::Byte { value: wool })))
    })
}

#[tokio::test]
async fn a_plugin_is_told_the_colour_of_a_sheep_and_whether_it_is_sheared() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(
        &instance,
        "sheep",
        [2.5, 63.0, 2.5],
        "{Color:14b,Sheared:1b}",
    );
    next(&mut ann, |s| {
        let sheep = spawned(s, "sheep");
        sheep.iter().any(|&id| shows(s, id, LIME | SHEARED))
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_is_told_the_colours_of_the_parents_of_a_lamb() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    for (color, z) in [(RED, 1.5), (BLUE, 2.5)] {
        let data = format!("{{Color:{color}b}}");
        scene::summon(&instance, "sheep", [2.5, 63.0, z], &data);
    }
    scene::give(&instance, "Ann", "golden_carrot", 8);
    let mut seen = next(&mut ann, |s| spawned(s, "sheep").len() == 2).await;
    let parents = spawned(&seen, "sheep");
    for &parent in &parents {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    let lamb_is_purple = |s: &[Other]| {
        let young = spawned(s, "sheep")
            .into_iter()
            .filter(|id| !parents.contains(id));
        young.into_iter().any(|id| shows(s, id, PURPLE))
    };
    if !lamb_is_purple(&seen) {
        let before = seen.clone();
        seen.extend(
            next(&mut ann, |s| {
                lamb_is_purple(&[before.as_slice(), s].concat())
            })
            .await,
        );
    }
    instance.shutdown().await;
}
