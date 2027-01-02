//! A bat that a plugin drives flies as fast as vanilla's and is heard taking off.

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::{Other, Seen};

use super::started;
use crate::common::worlds;
use crate::mobs_hurt::{next, spawned};

/// Vanilla's bat flies about 0.33 blocks a tick along each axis that it steers on, and clients
/// are told where it is every third tick. A drive alone reaches about two thirds of that.
const FAST: f64 = 0.85;

/// The most that the bat moved east from one place that the client was told of to the next.
fn longest_step(seen: &[Other], bat: i32) -> f64 {
    let east: Vec<f64> = seen
        .iter()
        .filter_map(|o| match o {
            Other::Moved { id, position, .. } if *id == bat => Some(position.0),
            _ => None,
        })
        .collect();
    east.windows(2).map(|w| w[1] - w[0]).fold(0.0, f64::max)
}

#[tokio::test]
async fn a_bat_of_a_plugin_is_heard_taking_off_and_flies_as_fast_as_vanillas() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    scene::summon(&instance, "bat", [0.5, 70.0, 4.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "bat").is_empty()).await;
    let bat = spawned(&seen, "bat")[0];
    scene::give(&instance, "Ann", "stick", 1);
    let takeoff = |s: &Seen| matches!(s, Seen::LevelEvent(1025, ..));
    let deadline = clock::now() + Duration::from_secs(30);
    let mut heard = Vec::new();
    while !heard.iter().any(takeoff) {
        assert!(clock::now() < deadline, "{heard:?}");
        heard.extend(worlds::seen(&mut ann, 100).await);
    }
    next(&mut ann, |s| longest_step(s, bat) > FAST).await;
    instance.shutdown().await;
}
