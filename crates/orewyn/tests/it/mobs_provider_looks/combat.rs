//! The combat poses of monsters that the plugin of a world's mobs (`test:herd`) sets: a
//! client is told the value of each key.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

/// What a client is told at an index.
#[derive(Debug, Clone, Copy)]
enum Told {
    Byte(i8),
    Yes,
}

/// The monsters and what each shows: the flags of a mob that attacks, the celebration of a
/// raider, the spell, the drink and the two keys of a piglin. A mind is not asked for a vex,
/// which flies, so an NPC shows its charge (`npc_forms`).
const SHOWN: [(&str, &[(u8, Told)]); 5] = [
    ("vindicator", &[(15, Told::Byte(0x04))]),
    ("pillager", &[(16, Told::Yes), (17, Told::Yes)]),
    ("evoker", &[(16, Told::Yes), (17, Told::Byte(2))]),
    ("witch", &[(16, Told::Yes), (17, Told::Yes)]),
    ("piglin", &[(18, Told::Yes), (19, Told::Yes)]),
];

fn shows(seen: &[Other]) -> bool {
    SHOWN.iter().all(|(kind, values)| {
        let Some(&mob) = spawned(seen, kind).first() else {
            return false;
        };
        values.iter().all(|&(index, told)| {
            matches!(
                (value(seen, mob, index), told),
                (Some(EntityDataValue::Byte { value }), Told::Byte(v)) if *value == v
            ) || matches!(
                (value(seen, mob, index), told),
                (Some(EntityDataValue::Boolean { value: true }), Told::Yes)
            )
        })
    })
}

#[tokio::test]
async fn a_client_sees_the_combat_poses_that_the_plugin_set() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    for (x, (kind, _)) in (-5_i32..).step_by(2).zip(SHOWN) {
        scene::summon(&instance, kind, [f64::from(x) + 0.5, 63.0, 2.5], "");
    }
    let mut seen = next(&mut ann, |s| {
        SHOWN.iter().all(|(kind, _)| !spawned(s, kind).is_empty())
    })
    .await;
    scene::give(&instance, "Ann", "feather", 1);
    let before = seen.clone();
    seen.extend(next(&mut ann, |s| shows(&[before.as_slice(), s].concat())).await);
    instance.shutdown().await;
}
