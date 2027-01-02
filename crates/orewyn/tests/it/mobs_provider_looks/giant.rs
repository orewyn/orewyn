//! The giant and the frostbite of `test:herd`, as a client sees them walk.

use super::{at, started};
use crate::common::scene;
use crate::mobs_hurt::{next, spawned};

#[tokio::test]
async fn a_giant_and_a_frostbite_walk_by_the_drive_of_their_minds() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "giant", [-6.5, 63.0, 0.5], "");
    scene::summon(&instance, "frostbite", [4.5, 63.0, 0.5], "");
    let both = |s: &[_]| ["giant", "frostbite"].map(|kind| spawned(s, kind).first().copied());
    let mut seen = next(&mut ann, |s| both(s).iter().all(Option::is_some)).await;
    let mobs = both(&seen).map(Option::unwrap);

    // Each mind walks its mob south, on the floor.
    let walked = |p: (f64, f64, f64)| p.2 > 3.0 && (p.1 - 63.0).abs() < 0.01;
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            let all = [before.as_slice(), s].concat();
            mobs.iter().all(|&mob| at(&all, mob).is_some_and(walked))
        })
        .await,
    );
    instance.shutdown().await;
}
