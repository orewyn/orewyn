//! Fish, and squids in [`squid`]: a client sees one swim in its pool, keep away from a player, flop and suffocate on
//! land, and stay as it is when `[plugins]` turns it off.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, registry_id, start};
use common::mobs::{dropped, spawned as count};

use crate::mobs_hurt::{config, next, spawned};

mod squid;

/// A pool east of Ann, who stands on the floor at the origin, and a cod in it at `x`.
async fn pool(extra: &str, x: f64) -> (Instance, TestClient, i32) {
    let instance = start(&format!("{}{extra}", config(None)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("fill 3 58 -8 26 62 8 water");
    instance.command(&format!("summon cod {x} 60 0.5"));
    let seen = next(&mut ann, |s| !spawned(s, "cod").is_empty()).await;
    let cod = spawned(&seen, "cod")[0];
    (instance, ann, cod)
}

/// Where the client is told the entity goes in this time.
async fn way(client: &mut TestClient, of: i32, time: Duration) -> Vec<(f64, f64, f64)> {
    let seen = client.others_for(time).await.unwrap();
    let moved = |o: &Other| match o {
        Other::Moved { id, position, .. } if *id == of => Some(*position),
        _ => None,
    };
    seen.iter().filter_map(moved).collect()
}

#[tokio::test]
async fn a_cod_swims_about_and_stays_in_its_pool() {
    let (instance, mut ann, cod) = pool("", 15.5).await;

    let way = way(&mut ann, cod, Duration::from_secs(20)).await;

    let left = |&(x, _, z): &(f64, f64, f64)| (x - 15.5).hypot(z - 0.5) > 2.0;
    assert!(way.iter().any(left), "{way:?}");
    let inside = |&(x, y, z): &(f64, f64, f64)| {
        (3.0..27.0).contains(&x) && (58.0..63.0).contains(&y) && (-8.0..9.0).contains(&z)
    };
    assert!(way.iter().all(inside), "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cod_keeps_away_from_a_player() {
    let (instance, mut ann, cod) = pool("", 4.5).await;

    // It began 4 blocks from her, inside the 8 that it keeps. A busy machine ticks
    // slowly, so this waits for the distance, not for a time.
    let far = |o: &Other| {
        matches!(o, Other::Moved { id, position, .. } if *id == cod
            && (position.0 - 0.5).hypot(position.2 - 0.5) > 8.0)
    };
    next(&mut ann, |s| s.iter().any(far)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cod_on_land_flops_suffocates_and_drops_itself() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cod 10.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cod").is_empty()).await;
    let cod = spawned(&seen, "cod")[0];

    let flops = way(&mut ann, cod, Duration::from_secs(3)).await;
    assert!(flops.iter().any(|p| p.1 > 63.3), "{flops:?}");

    // 15 seconds of air, then 2 damage a second against a health of 3.
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&cod));
    let seen = next(&mut ann, |s| s.iter().any(gone) && count(s, "item") > 0).await;
    let fish = registry_id("item", "cod");
    assert!(dropped(&seen).contains(&fish), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cod_that_is_turned_off_does_not_swim() {
    let off = "\n[plugins]\n\"vanilla:mobs/cod\" = false\n";
    let (instance, mut ann, cod) = pool(off, 15.5).await;

    let way = way(&mut ann, cod, Duration::from_secs(5)).await;

    for (x, _, z) in way {
        assert!((x - 15.5).abs() < 0.01 && (z - 0.5).abs() < 0.01, "{x} {z}");
    }
    instance.shutdown().await;
}
