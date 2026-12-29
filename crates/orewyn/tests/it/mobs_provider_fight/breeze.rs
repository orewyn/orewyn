//! The wind charge of a breeze, as a plugin's mob shoots it (`test:herd`): a client sees it
//! is pushed by its burst and hits it back (issues #2879).

use std::time::{Duration, Instant};

use orewyn::tools::testclient::Fought;

use super::hunted;
use crate::common::clock::InGame;
use crate::mobs_hurt::{next, spawned};

/// Looking west, at the skeleton.
const WEST: f32 = 90.0;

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

#[tokio::test]
async fn a_players_hit_turns_its_breeze_charge_back() {
    let (instance, mut ann, skeleton) = hunted().await;
    // A move of her own, as her client would have to confirm a teleport.
    ann.move_to(7.5, 63.0, 0.5).await.unwrap();
    ann.look(WEST, 0.0).await.unwrap();
    // A command could overtake the move, and the skeleton would aim where she stood before.
    ann.fought_in(Duration::from_millis(500)).await.unwrap();
    instance.command("give Ann breeze_rod");

    let shown = next(&mut ann, |s| !spawned(s, "breeze_wind_charge").is_empty()).await;
    let charge = spawned(&shown, "breeze_wind_charge")[0];
    instance.command("clear Ann");

    // The charge is Ann's once turned, so the skeleton that shot it is hurt by someone else.
    let hers = |f: &Fought| matches!(f, Fought::Damaged { id, cause: Some(c), .. } if *id == skeleton && *c != skeleton);
    let mut fought = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !fought.iter().any(hers) {
        assert!(Instant::now() < deadline, "{fought:#?}");
        // It is out of reach at first, so swing until it is near enough.
        ann.attack(charge).await.unwrap();
        fought.extend(ann.fought_in(Duration::from_millis(50)).await.unwrap());
    }
    instance.shutdown().await;
}
