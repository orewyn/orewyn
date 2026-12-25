//! Squids: a client sees them swim in pulses, squirt ink and flee when hit, a glow squid go
//! dark, both suffocate on land and drop their ink, and `[plugins]` turns one off alone.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{joined, registry_id, start};
use common::mobs::{dropped, spawned as count};

use crate::mobs_hurt::{config, next, spawned};

/// The entity event that starts a stroke of the tentacles.
const STROKE: i8 = 19;

/// A pool east of Ann, who stands on the floor at the origin, and a squid in it at `x`.
async fn pool(kind: &str, extra: &str, x: f64) -> (Instance, TestClient, i32) {
    let instance = start(&format!("{}{extra}", config(None)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("fill 2 58 -8 26 63 8 water");
    instance.command(&format!("summon {kind} {x} 60 0.5"));
    let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
    let squid = spawned(&seen, kind)[0];
    (instance, ann, squid)
}

fn way(seen: &[Other], of: i32) -> Vec<(f64, f64, f64)> {
    let moved = |o: &Other| match o {
        Other::Moved { id, position, .. } if *id == of => Some(*position),
        _ => None,
    };
    seen.iter().filter_map(moved).collect()
}

#[tokio::test]
async fn squids_swim_in_pulses_and_stay_in_their_pool() {
    for kind in ["squid", "glow_squid"] {
        let (instance, mut ann, squid) = pool(kind, "", 14.5).await;

        let seen = ann.others_for(Duration::from_secs(10)).await.unwrap();

        let strokes = seen
            .iter()
            .filter(|o| **o == Other::Signalled(squid, STROKE));
        // A stroke takes 31 to 63 ticks.
        assert!(strokes.count() >= 3, "{kind}: {seen:#?}");
        let way = way(&seen, squid);
        let left = |&(x, y, z): &(f64, f64, f64)| {
            (x - 14.5).hypot(z - 0.5) > 1.0 || (y - 60.0).abs() > 1.0
        };
        assert!(way.iter().any(left), "{kind}: {way:?}");
        let inside = |&(x, y, z): &(f64, f64, f64)| {
            (2.0..27.0).contains(&x) && (58.0..64.0).contains(&y) && (-8.0..9.0).contains(&z)
        };
        assert!(way.iter().all(inside), "{kind}: {way:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_hit_squid_squirts_ink_and_flees() {
    let (instance, mut ann, squid) = pool("squid", "", 2.5).await;
    instance.command("tp @e[type=squid] 2.5 63 0.5");

    ann.attack(squid).await.unwrap();
    let seen = ann.seen_for(Duration::from_secs(1)).await.unwrap();

    let ink = |s: &&Seen| matches!(s, Seen::Particles(name, ..) if name == "SquidInk");
    assert_eq!(seen.iter().filter(ink).count(), 30, "{seen:#?}");
    let seen = ann.others_for(Duration::from_secs(8)).await.unwrap();
    let way = way(&seen, squid);
    let far = way.iter().any(|&(x, _, z)| (x - 0.5).hypot(z - 0.5) > 5.0);
    assert!(far, "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_glow_squid_goes_dark() {
    let (instance, mut ann, squid) = pool("glow_squid", "", 2.5).await;
    instance.command("tp @e[type=glow_squid] 2.5 63 0.5");

    ann.attack(squid).await.unwrap();

    let dark = |ticks: i32| {
        move |o: &Other| {
            matches!(o, Other::Described { id, values } if *id == squid
                && values.contains(&(18, EntityDataValue::Int { value: VarInt(ticks) })))
        }
    };
    next(&mut ann, |s| s.iter().any(dark(99))).await;
    next(&mut ann, |s| s.iter().any(dark(0))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn squids_on_land_suffocate_and_drop_their_ink() {
    for (kind, ink) in [("squid", "ink_sac"), ("glow_squid", "glow_ink_sac")] {
        let instance = start(&config(None), "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command(&format!("summon {kind} 8.5 63 0.5"));
        let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
        let squid = spawned(&seen, kind)[0];

        // 15 seconds of air, then 2 damage a second against a health of 10.
        let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&squid));
        let seen = next(&mut ann, |s| s.iter().any(gone) && count(s, "item") > 0).await;
        assert!(
            dropped(&seen).contains(&registry_id("item", ink)),
            "{seen:#?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_squid_that_is_turned_off_does_not_swim() {
    let off = "\n[plugins]\n\"vanilla:mobs/squid\" = false\n";
    let (instance, mut ann, squid) = pool("squid", off, 14.5).await;

    let seen = ann.others_for(Duration::from_secs(5)).await.unwrap();

    for (x, _, z) in way(&seen, squid) {
        assert!((x - 14.5).abs() < 0.01 && (z - 0.5).abs() < 0.01, "{x} {z}");
    }
    assert!(
        !seen.contains(&Other::Signalled(squid, STROKE)),
        "{seen:#?}"
    );
    instance.shutdown().await;
}
