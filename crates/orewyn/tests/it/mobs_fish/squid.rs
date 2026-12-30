//! Squids: a client sees them swim in pulses, squirt ink and flee when hit, a glow squid go
//! dark, both suffocate on land and drop their ink, and `[plugins]` turns one off alone.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use common::building::{joined, registry_id, start};
use common::mobs::removed;
use common::mobs::{dropped, spawned as count};
use common::worlds::{nothing_for, others_nothing_for, until};

use crate::mobs_hurt::{config, next, spawned};

/// The entity event that starts a stroke of the tentacles.
const STROKE: i8 = 19;

/// A pool east of Ann, who stands on the floor at the origin, and a squid in it at `x`.
async fn pool(kind: &str, extra: &str, x: f64) -> (Instance, TestClient, i32) {
    let instance = start(&format!("{}{extra}", config(None)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // The floor ends at y = 62, so the top layer of the pool needs a wall of its own.
    instance.command("fill 1 63 -9 27 63 9 stone");
    instance.command("fill 2 58 -8 26 63 8 water");
    instance.command(&format!("summon {kind} {x} 60 0.5"));
    let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
    let squid = spawned(&seen, kind)[0];
    (instance, ann, squid)
}

pub(super) fn way(seen: &[Other], of: i32) -> Vec<(f64, f64, f64)> {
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

        let strokes = |s: &[Other]| {
            let stroke = Other::Signalled(squid, STROKE);
            s.iter().filter(|o| **o == stroke).count()
        };
        let left = |&(x, y, z): &(f64, f64, f64)| {
            (x - 14.5).hypot(z - 0.5) > 1.0 || (y - 60.0).abs() > 1.0
        };
        // A stroke takes 31 to 63 ticks.
        let seen = next(&mut ann, |s| {
            strokes(s) >= 3 && way(s, squid).iter().any(left)
        })
        .await;

        let way = way(&seen, squid);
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
    let ink = |s: &Seen| matches!(s, Seen::Particles(name, ..) if name == "SquidInk");
    let ink_count = |got: &[Seen]| got.iter().filter(|s| ink(s)).count();
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let seen = until(&mut ann, read, |got| ink_count(got) >= 30).await;
    assert_eq!(ink_count(&seen), 30, "{seen:#?}");
    nothing_for(&mut ann, 1_000, ink).await;
    let far = |&(x, _, z): &(f64, f64, f64)| (x - 0.5).hypot(z - 0.5) > 5.0;
    next(&mut ann, |s| way(s, squid).iter().any(far)).await;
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
    hurry();
    for (kind, ink) in [("squid", "ink_sac"), ("glow_squid", "glow_ink_sac")] {
        let instance = start(&config(None), "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command(&format!("summon {kind} 8.5 63 0.5"));
        let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
        let squid = spawned(&seen, kind)[0];

        // 15 seconds of air, then 2 damage a second against a health of 10.
        let seen = next(&mut ann, |s| removed(s, squid) && count(s, "item") > 0).await;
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

    let swims = |o: &Other| {
        let still =
            |&(x, _, z): &(f64, f64, f64)| (x - 14.5).abs() < 0.01 && (z - 0.5).abs() < 0.01;
        *o == Other::Signalled(squid, STROKE)
            || !way(std::slice::from_ref(o), squid).iter().all(still)
    };
    others_nothing_for(&mut ann, 5_000, swims).await;
    instance.shutdown().await;
}
