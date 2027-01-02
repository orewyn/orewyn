//! The ghasts, phantoms, vexes, blazes, breezes and Wither of `test:herd`, as a client sees
//! each move through the air by its drive, and the Wither turns its heads.

use crate::common::scene;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;
use orewyn::wire::VarInt;

use super::{at, started, started_known, value};
use crate::mobs_hurt::{next, spawned};

/// The indices of whom the middle, right and left head of the Wither look at.
const HEADS: [u8; 3] = [16, 17, 18];

/// The index of the ticks of the Wither's blue start.
const INVULNERABLE: u8 = 19;

#[tokio::test]
async fn each_flier_goes_by_the_drive_of_its_mind() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    // Across the way of the vex.
    scene::fill(&instance, [8, 63, 5], [12, 66, 5], "stone");
    let summoned = [
        ("ghast", -14.0),
        ("happy_ghast", -7.0),
        ("phantom", -2.0),
        ("blaze", 3.0),
        ("breeze", 6.0),
        ("vex", 10.5),
        ("wither", 15.5),
    ];
    for (kind, x) in summoned {
        scene::summon(&instance, kind, [x, 63.0, 0.5], "");
    }
    let mut seen = next(&mut ann, |s| {
        summoned
            .iter()
            .all(|(kind, _)| !spawned(s, kind).is_empty())
    })
    .await;
    let mob = |seen: &[Other], kind: &str| spawned(seen, kind)[0];
    let [ghast, happy, phantom, blaze, breeze, vex, wither] =
        summoned.map(|(kind, _)| mob(&seen, kind));

    scene::give(&instance, "Ann", "compass", 1);
    let reached = |s: &[Other]| {
        let went = |id, high: f64, south: f64| {
            (s.iter()).any(|o| matches!(o, Other::Moved { id: of, position: p, .. } if *of == id && p.1 > high && p.2 > south))
        };
        went(ghast, 66.0, 4.0)
            && went(happy, 66.0, 4.0)
            && went(phantom, 66.0, 4.0)
            && went(wither, 66.0, 4.0)
            && went(blaze, 66.0, 0.0)
            // A breeze's long jump clears more than a jump of 1.25 blocks.
            && went(breeze, 65.0, 3.0)
            && went(vex, 62.5, 8.0)
    };
    seen.extend(next(&mut ann, reached).await);
    // The vex went through the wall, not over it.
    assert!(at(&seen, vex).unwrap().1 < 64.0, "{:?}", at(&seen, vex));
    assert_eq!(
        value(&seen, wither, INVULNERABLE),
        Some(&EntityDataValue::Int { value: VarInt(110) }),
    );

    // Undriven, those that gravity pulls come down unhurt.
    scene::clear(&instance, "Ann");
    seen.extend(next(&mut ann, |s| at(s, blaze).is_some_and(|p| p.1 < 63.1)).await);
    // What hurts a mob that landed is told before what comes after it.
    scene::summon(&instance, "cow", [0.5, 63.0, -3.5], "");
    seen.extend(next(&mut ann, |s| !spawned(s, "cow").is_empty()).await);
    let harmed = seen.iter().any(|o| match o {
        Other::Damaged(id) => [blaze, breeze].contains(id),
        _ => false,
    });
    assert!(!harmed, "{seen:#?}");
    instance.shutdown().await;
}

/// Whether the client was last told that the heads of `wither` look at `targets`, 0 for none.
fn looks_at(seen: &[Other], wither: i32, targets: [i32; 3]) -> bool {
    HEADS.into_iter().zip(targets).all(|(index, target)| {
        let told = EntityDataValue::Int {
            value: VarInt(target),
        };
        value(seen, wither, index) == Some(&told)
    })
}

#[tokio::test]
async fn each_head_of_a_wither_looks_at_whom_its_mind_names() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann, ann_id) = started_known(&dir.path().join("world")).await;
    scene::summon(&instance, "wither", [3.5, 63.0, 0.5], "");
    scene::summon(&instance, "wither", [9.5, 63.0, 0.5], "");
    let mut seen = next(&mut ann, |s| spawned(s, "wither").len() == 2).await;
    let withers = [spawned(&seen, "wither")[0], spawned(&seen, "wither")[1]];

    scene::give(&instance, "Ann", "bamboo", 1);
    let turned = |s: &[Other]| {
        looks_at(s, withers[0], [ann_id, withers[1], ann_id])
            && looks_at(s, withers[1], [ann_id, withers[0], ann_id])
    };
    let before = seen.clone();
    seen.extend(next(&mut ann, |s| turned(&[&before, s].concat())).await);

    scene::clear(&instance, "Ann");
    let before = seen.clone();
    next(&mut ann, |s| {
        let got = [&before, s].concat();
        withers.iter().all(|&w| looks_at(&got, w, [0; 3]))
    })
    .await;
    instance.shutdown().await;
}
