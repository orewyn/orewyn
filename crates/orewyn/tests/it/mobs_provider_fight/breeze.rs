//! The wind charge of a breeze, as a plugin's mob shoots it (`test:herd`): a client sees it
//! and is pushed by its burst (issue #2879).

use std::time::{Duration, Instant};

use orewyn::tools::testclient::Fought;

use super::hunted;
use crate::common::clock::InGame;
use crate::mobs_hurt::{next, spawned};

#[tokio::test]
async fn the_burst_of_its_breeze_charge_pushes() {
    let (instance, mut ann, _) = hunted().await;
    instance.command("tp Ann 6.5 63 0.5");
    instance.command("give Ann breeze_rod");

    let seen = next(&mut ann, |s| !spawned(s, "breeze_wind_charge").is_empty()).await;
    assert!(!spawned(&seen, "breeze_wind_charge").is_empty());
    let pushed =
        |f: &Fought| matches!(f, Fought::Impulse { velocity, .. } if *velocity != (0.0, 0.0, 0.0));
    let mut fought = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !fought.iter().any(pushed) {
        assert!(Instant::now() < deadline, "{fought:#?}");
        fought.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}
