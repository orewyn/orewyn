//! The fire immune types of vanilla in lava, with the health that `test:herd` gives them.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{started, value};
use crate::common::worlds::{no_others_for, others_until};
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
    scene::summon(&instance, "cow", [-5.5, 63.0, 8.5], "{NoAI:1b}");
    for (i, kind) in TYPES.iter().enumerate() {
        let x = i * 2;
        scene::summon(
            &instance,
            kind,
            [f64::from(u8::try_from(x).unwrap()) + 0.5, 63.0, 8.5],
            "{NoAI:1b}",
        );
    }
    let mut seen = next(&mut ann, |s| {
        !spawned(s, "cow").is_empty() && TYPES.iter().all(|kind| !spawned(s, kind).is_empty())
    })
    .await;
    let cow = spawned(&seen, "cow")[0];
    // Their chunks are loaded once the mobs are seen. The cow shows that the lava burns.
    scene::fill(&instance, [-8, 63, 6], [24, 63, 12], "lava");
    seen.extend(others_until(&mut ann, |got| got.contains(&Other::Damaged(cow))).await);
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    let immune = TYPES.map(|kind| spawned(&seen, kind)[0]);
    let harm = |o: &Other| match o {
        Other::Damaged(id) => immune.contains(id),
        Other::Removed(ids) => ids.iter().any(|id| immune.contains(id)),
        _ => false,
    };
    seen.extend(no_others_for(&mut ann, 3_000, harm).await);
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
