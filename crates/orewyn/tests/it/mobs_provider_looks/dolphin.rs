//! Dolphins run by the plugin of a world's mobs (`test:herd`): a client sees them swim and leap
//! out of the water, and sees none of them flop or drown as a fish does.

use crate::common::clock;
use crate::common::scene;
use std::path::Path;
use std::time::Duration;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::tools::testclient::Other;
use orewyn::wire::{Nbt, NbtCompound};

use super::at;
use super::axolotl::{pool, started};
use crate::common::building::state;
use crate::common::clock::InGame;
use crate::common::worlds::{no_others_for, others_until};
use crate::mobs_hurt::{next, spawned};
use crate::saved_entities::{DIMENSION, version, write};

#[tokio::test]
async fn a_dolphin_holds_its_breath_swims_and_leaps() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started("creative", &dir.path().join("world")).await;
    scene::summon(&instance, "dolphin", [-2.5, 63.0, 0.5], "");
    let mut seen = next(&mut ann, |s| spawned(s, "dolphin").len() == 1).await;
    let dry = spawned(&seen, "dolphin")[0];
    pool(&instance, &mut ann).await;
    scene::summon(&instance, "dolphin", [5.5, 61.0, 0.5], "");
    let before = seen.clone();
    seen.extend(
        others_until(&mut ann, |got| {
            spawned(&[&before, got].concat(), "dolphin").len() == 2
        })
        .await,
    );
    let swimmer = spawned(&seen, "dolphin")[1];
    // Longer than a land mob lasts under water, or a fish out of it.
    let harmed = |o: &Other| match o {
        Other::Damaged(_) => true,
        Other::Removed(ids) => ids.contains(&dry) || ids.contains(&swimmer),
        _ => false,
    };
    let quiet = no_others_for(&mut ann, 22_000, harmed).await;
    // Nor does the one on land flop about.
    let flopped = at(&quiet, dry).is_some_and(|p| p.1 > 63.1);
    assert!(!flopped, "{quiet:#?}");

    scene::give(&instance, "Ann", "compass", 1);
    next(&mut ann, |got| at(got, swimmer).is_some_and(|p| p.2 > 2.0)).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "feather", 1);
    // The pool's water ends just under 63.
    next(&mut ann, |got| at(got, swimmer).is_some_and(|p| p.1 > 63.5)).await;
    instance.shutdown().await;
}

/// The one entity of the first chunk, as it was saved.
fn saved(world: &Path) -> NbtCompound {
    let folder = WorldFolder::new(world);
    let mut regions = folder.entities(DIMENSION, false).unwrap();
    let chunk = EntityChunk::load(&mut regions, 0, 0, version()).unwrap();
    let entities = chunk.unwrap().entities;
    assert_eq!(entities.len(), 1);
    entities[0].encode()
}

fn air(entity: &NbtCompound) -> i16 {
    match entity.get("Air") {
        Some(Nbt::Short(air)) => *air,
        other => panic!("no air: {other:?}"),
    }
}

/// Vanilla's `Air`, on the scale of the 4,800 ticks that a dolphin holds its breath.
#[tokio::test]
async fn a_dolphin_keeps_its_air_over_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let (instance, mut ann) = started("creative", &path).await;
    assert!(
        ann.wait_for_chunks(25, Duration::from_secs(30))
            .await
            .unwrap()
    );
    // Water with ground above it, so that the dolphin cannot come up for air.
    scene::fill(&instance, [3, 55, -2], [7, 59, 2], "water");
    let deadline = clock::now() + Duration::from_secs(30);
    while ann.block_at(5, 56, 0) != state("water") {
        assert!(clock::now() < deadline, "the water was not filled");
        ann.seen_in(Duration::from_millis(100)).await.unwrap();
    }
    scene::summon(&instance, "dolphin", [5.5, 56.0, 0.5], "");
    ann.others_in(Duration::from_secs(3)).await.unwrap();
    instance.shutdown().await;
    let dolphin = saved(&path);
    let left = air(&dolphin);
    assert!((4_000..4_800).contains(&left), "{left}");

    // As vanilla would have saved it later.
    write(&path, &[dolphin.with("Air", Nbt::Short(1_000))]);
    let (instance, mut ann) = started("creative", &path).await;
    ann.others_in(Duration::from_secs(3)).await.unwrap();
    instance.shutdown().await;
    let left = air(&saved(&path));
    assert!((500..1_000).contains(&left), "{left}");
}
