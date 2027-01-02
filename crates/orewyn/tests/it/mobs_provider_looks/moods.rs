//! The moods of a bee, a cat, a creaking and a warden that the plugin sets and takes back.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

/// Each type with the indices of what the plugin sets on it.
const MOODS: [(&str, &[u8]); 4] = [
    ("bee", &[18, 19]),
    ("cat", &[21, 22]),
    ("creaking", &[17, 18]),
    ("warden", &[16]),
];

/// Whether the value is the one that the plugin sets for a mood, or for its end.
fn shows(value: &EntityDataValue, on: bool) -> bool {
    match value {
        // The flags of a bee: that it has stung.
        EntityDataValue::Byte { value } => (value & 0x04 != 0) == on,
        // Until when a bee is angry.
        EntityDataValue::Long { value } => (value.0 == i64::MAX) == on,
        EntityDataValue::Int { value } => value.0 == if on { 80 } else { 0 },
        EntityDataValue::Boolean { value } => *value == on,
        _ => false,
    }
}

fn all_show(seen: &[Other], on: bool) -> bool {
    MOODS.iter().all(|(kind, indices)| {
        spawned(seen, kind).first().is_some_and(|&mob| {
            indices
                .iter()
                .all(|&i| value(seen, mob, i).is_some_and(|v| shows(v, on)))
        })
    })
}

#[tokio::test]
async fn a_client_sees_the_moods_of_bees_cats_creakings_and_wardens_come_and_go() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    for (i, (kind, _)) in MOODS.iter().enumerate() {
        let x = i * 2;
        scene::summon(
            &instance,
            kind,
            [f64::from(u8::try_from(x).unwrap()) + 0.5, 63.0, 3.5],
            "",
        );
    }
    let mut seen = next(&mut ann, |s| {
        MOODS.iter().all(|(kind, _)| !spawned(s, kind).is_empty())
    })
    .await;

    for (item, on) in [("feather", true), ("bone", false)] {
        scene::clear(&instance, "Ann");
        scene::stack(&instance, "Ann", item);
        let before = seen.clone();
        seen.extend(next(&mut ann, |s| all_show(&[&before, s].concat(), on)).await);
    }

    // One who joins later sees the same.
    let (mut bob, _) = crate::common::worlds::join(&instance, "Bob").await;
    next(&mut bob, |got| {
        spawned(got, "warden")
            .first()
            .is_some_and(|&warden| value(got, warden, 16).is_some_and(|v| shows(v, false)))
    })
    .await;
    instance.shutdown().await;
}
