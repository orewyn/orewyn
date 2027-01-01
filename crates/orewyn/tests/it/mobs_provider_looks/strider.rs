//! The strider of `test:herd`, as a client sees it cross lava, show cold and take water.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

use super::{at, started, value};
use crate::common::worlds::no_others_for;
use crate::mobs_hurt::{next, spawned};

/// Whether the strider shows that it is cold.
const COLD: u8 = 19;

fn harmed(seen: &[Other], strider: i32) -> bool {
    seen.iter().any(|o| match o {
        Other::Damaged(id) => *id == strider,
        Other::Removed(ids) => ids.contains(&strider),
        _ => false,
    })
}

#[tokio::test]
async fn a_strider_walks_over_lava_and_land_shows_cold_and_only_water_hurts_it() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "strider", [4.5, 63.0, 0.5], "");
    let mut seen = next(&mut ann, |s| spawned(s, "strider").len() == 1).await;
    let strider = spawned(&seen, "strider")[0];
    // A lake of lava between two shores. Its chunk is loaded once a mob is seen in it.
    scene::fill(&instance, [2, 61, 2], [6, 62, 6], "lava");

    // On the surface of the lake, half a block below the shore, and out onto the far one.
    scene::give(&instance, "Ann", "compass", 1);
    let on_lava = |p: (f64, f64, f64)| p.2 > 3.0 && p.2 < 5.0 && (p.1 - 62.5).abs() < 0.01;
    seen.extend(next(&mut ann, |s| at(s, strider).is_some_and(on_lava)).await);
    let across = |p: (f64, f64, f64)| p.2 > 7.5 && (p.1 - 63.0).abs() < 0.01;
    seen.extend(next(&mut ann, |s| at(s, strider).is_some_and(across)).await);
    scene::clear(&instance, "Ann");

    // Back on the lava it takes no harm and shows no flames.
    scene::teleport(&instance, "@e[type=strider,limit=1]", [4.5, 63.0, 4.5]);
    let back = |p: (f64, f64, f64)| p.2 < 6.0 && (p.1 - 62.5).abs() < 0.01;
    seen.extend(next(&mut ann, |s| at(s, strider).is_some_and(back)).await);
    let harm = |o: &Other| harmed(std::slice::from_ref(o), strider);
    seen.extend(no_others_for(&mut ann, 2_000, harm).await);
    assert!(!harmed(&seen, strider), "{seen:#?}");
    let burning = matches!(
        value(&seen, strider, 0),
        Some(EntityDataValue::Byte { value }) if value & 1 != 0
    );
    assert!(!burning, "{seen:#?}");
    assert!(
        at(&seen, strider).is_some_and(|p| (p.1 - 62.5).abs() < 0.01),
        "{seen:#?}"
    );

    scene::give(&instance, "Ann", "feather", 1);
    next(&mut ann, |s| {
        matches!(
            value(s, strider, COLD),
            Some(EntityDataValue::Boolean { value: true })
        )
    })
    .await;

    scene::fill(&instance, [2, 61, 2], [6, 62, 6], "water");
    next(&mut ann, |s| harmed(s, strider)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_strider_finds_its_way_around_a_wall_that_goes_up_across_its_path() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "strider", [2.5, 63.0, 3.5], "");
    let seen = next(&mut ann, |s| spawned(s, "strider").len() == 1).await;
    let strider = spawned(&seen, "strider")[0];
    scene::fill(&instance, [0, 62, 2], [8, 62, 12], "lava");
    scene::give(&instance, "Ann", "map", 1);
    let on_lava = |p: (f64, f64, f64)| (p.1 - 62.5).abs() < 0.01;
    let set_off = |p: (f64, f64, f64)| p.2 > 4.0 && on_lava(p);
    next(&mut ann, |s| at(s, strider).is_some_and(set_off)).await;
    // A wall across the lake with its only near gap in the east, built after the strider
    // set off, so that the path it has ends at the wall.
    scene::fill(&instance, [-8, 62, 7], [6, 64, 7], "stone");
    let in_gap = |p: (f64, f64, f64)| p.0 > 7.0 && (p.2 - 7.5).abs() < 1.0 && on_lava(p);
    next(&mut ann, |s| at(s, strider).is_some_and(in_gap)).await;
    let across = |p: (f64, f64, f64)| p.0 < 4.0 && p.2 > 10.5 && on_lava(p);
    next(&mut ann, |s| at(s, strider).is_some_and(across)).await;
    instance.shutdown().await;
}
