//! Hardcore worlds, as a client sees them (issue #418).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use crate::common;
use common::beds::{die_and_respawn, killer, stand, target, walk_to_ann};
use common::building::{start, world};
use common::worlds::{join, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::Difficulty;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

const SPECTATOR: u8 = 3;

fn config(path: &Path, hardcore: bool) -> String {
    let key = if hardcore { "hardcore = true\n" } else { "" };
    world("survival", 8.5, Some(path)) + key
}

/// Bob comes back: whether his hearts are hardcore, and what he is told.
async fn back(instance: &Instance) -> (TestClient, bool, Vec<Seen>) {
    let (mut bob, joined) = join(instance, "Bob").await;
    let got = seen(&mut bob, 1_000).await;
    (bob, joined.hardcore, got)
}

/// Whether the client was told to leave the mode that every client starts in.
fn left_spectator(got: &[Seen]) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::GameMode(mode) if *mode != SPECTATOR))
}

#[tokio::test]
async fn a_hardcore_death_leaves_a_spectator_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = start(&config(&path, true), "stone").await;
    let mut ann = killer(&instance).await;
    let (bob, hardcore, got) = back(&instance).await;
    assert!(hardcore);
    assert!(left_spectator(&got), "Bob plays survival: {got:?}");
    drop(bob);
    let mut bob = stand(&instance, "Bob", 0.5).await;
    instance.command("difficulty easy");
    let told = bob.fought_for(Duration::from_millis(500)).await.unwrap();
    assert!(
        !told.contains(&Fought::Difficulty(Difficulty::Easy)),
        "{told:?}"
    );
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    assert!(got.contains(&Seen::GameMode(SPECTATOR)), "{got:?}");
    drop(bob);
    instance.shutdown().await;

    // The save says hardcore now, so the config does not have to.
    let instance = start(&config(&path, false), "stone").await;
    let (_bob, hardcore, got) = back(&instance).await;
    assert!(hardcore);
    assert!(!left_spectator(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn who_leaves_dead_comes_back_as_a_spectator() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = start(&config(&path, true), "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    for _ in 0..4 {
        ann.attack(id).await.unwrap();
        bob.fought_for(Duration::from_millis(800)).await.unwrap();
    }
    drop(bob);
    seen(&mut ann, 500).await;
    let (_bob, _, got) = back(&instance).await;
    assert!(!left_spectator(&got), "{got:?}");
    instance.shutdown().await;
}
