//! The ghasts, phantoms, vexes, blazes, breezes and Wither of `test:herd`, as a client sees
//! each move through the air by its drive.

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;
use orewyn::wire::VarInt;

use super::{at, started, value};
use crate::mobs_hurt::{next, spawned};

/// The index of the ticks of the Wither's blue start.
const INVULNERABLE: u8 = 19;

#[tokio::test]
async fn each_flier_goes_by_the_drive_of_its_mind() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    // Across the way of the vex.
    instance.command("fill 8 63 5 12 66 5 stone");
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
        instance.command(&format!("summon {kind} {x} 63 0.5"));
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

    instance.command("give Ann compass");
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
    instance.command("clear Ann");
    seen.extend(next(&mut ann, |s| at(s, blaze).is_some_and(|p| p.1 < 63.1)).await);
    // What hurts a mob that landed is told before what comes after it.
    instance.command("summon cow 0.5 63 -3.5");
    seen.extend(next(&mut ann, |s| !spawned(s, "cow").is_empty()).await);
    let harmed = seen.iter().any(|o| match o {
        Other::Damaged(id) => [blaze, breeze].contains(id),
        _ => false,
    });
    assert!(!harmed, "{seen:#?}");
    instance.shutdown().await;
}
