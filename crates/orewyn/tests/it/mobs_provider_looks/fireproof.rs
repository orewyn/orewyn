//! The fire immune types of vanilla in lava, with the health that `test:herd` gives them.

use std::time::Duration;

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::mobs_hurt::{next, spawned};

const TYPES: [&str; 12] = [
    "blaze",
    "ender_dragon",
    "ghast",
    "magma_cube",
    "shulker",
    "strider",
    "vex",
    "warden",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombified_piglin",
];

#[tokio::test]
async fn the_fire_immune_types_of_vanilla_do_not_burn_in_lava() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    instance.command("summon cow -5.5 63 8.5 {NoAI:1b}");
    for (i, kind) in TYPES.iter().enumerate() {
        let x = i * 2;
        instance.command(&format!("summon {kind} {x}.5 63 8.5 {{NoAI:1b}}"));
    }
    let mut seen = next(&mut ann, |s| {
        !spawned(s, "cow").is_empty() && TYPES.iter().all(|kind| !spawned(s, kind).is_empty())
    })
    .await;
    let cow = spawned(&seen, "cow")[0];
    // Their chunks are loaded once the mobs are seen. The cow shows that the lava burns.
    instance.command("fill -8 63 6 24 63 12 lava");
    seen.extend(ann.others_for(Duration::from_secs(3)).await.unwrap());
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    let harmed: Vec<_> = TYPES
        .into_iter()
        .filter(|kind| {
            let mob = spawned(&seen, kind)[0];
            let burning = matches!(
                value(&seen, mob, 0),
                Some(EntityDataValue::Byte { value }) if value & 1 != 0
            );
            burning
                || seen.iter().any(|o| match o {
                    Other::Damaged(id) => *id == mob,
                    Other::Removed(ids) => ids.contains(&mob),
                    _ => false,
                })
        })
        .collect();
    assert!(harmed.is_empty(), "{harmed:?}");
    instance.shutdown().await;
}
