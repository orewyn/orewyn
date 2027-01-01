//! The parrot of `test:herd`, as a client sees it fly and fall.

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::Other;

use super::{at, started};
use crate::common::worlds::no_others_for;
use crate::mobs_hurt::{next, spawned};

#[tokio::test]
async fn a_parrot_sinks_slowly_unhurt_and_flies_by_a_drive_and_along_a_path() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    let dropped = clock::now();
    scene::summon(&instance, "parrot", [0.5, 90.0, -2.5], "");
    let mut seen = next(&mut ann, |s| spawned(s, "parrot").len() == 1).await;
    let parrot = spawned(&seen, "parrot")[0];
    let down = next(&mut ann, |s| at(s, parrot).is_some_and(|p| p.1 < 63.1)).await;
    // A fall of 27 blocks takes a mob that does not flap about 2 seconds.
    assert!(
        clock::since(dropped) > Duration::from_secs(7),
        "{:?}",
        clock::since(dropped)
    );
    seen.extend(down);
    let harm = |o: &Other| match o {
        Other::Damaged(_) => true,
        Other::Removed(ids) => ids.contains(&parrot),
        _ => false,
    };
    seen.extend(no_others_for(&mut ann, 1_000, harm).await);
    assert!(!seen.iter().any(harm), "{seen:#?}");

    // By its drive: up, then south.
    scene::give(&instance, "Ann", "compass", 1);
    next(&mut ann, |s| {
        at(s, parrot).is_some_and(|p| p.1 > 66.5 && p.2 > 2.0)
    })
    .await;

    // Along a path: to the west, at the height of its goal.
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "feather", 1);
    next(&mut ann, |s| {
        at(s, parrot).is_some_and(|p| p.0 < -6.0 && (p.1 - 68.0).abs() < 1.5)
    })
    .await;
    instance.shutdown().await;
}
