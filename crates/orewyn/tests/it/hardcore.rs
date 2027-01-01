//! Hardcore worlds, as a client sees them (issue #418).

use crate::common::scene;
use std::path::Path;

use crate::common;
use common::beds::{die_and_respawn, died, kill, killer, stand, target, walk_to_ann};
use common::building::world;
use common::status::online;
use common::worlds::{fought_until, join, nothing_for, others_until, round_trip, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::Difficulty;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

const SPECTATOR: u8 = 3;

fn config(path: &Path, hardcore: bool) -> String {
    let key = if hardcore { "hardcore = true\n" } else { "" };
    world("survival", 8.5, Some(path)) + key
}

/// Bob comes back: whether his hearts are hardcore.
async fn back(instance: &Instance) -> (TestClient, bool) {
    let (bob, joined) = join(instance, "Bob").await;
    (bob, joined.hardcore)
}

/// Whether the client was told to leave the mode that every client starts in.
fn left_spectator(got: &[Seen]) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::GameMode(mode) if *mode != SPECTATOR))
}

/// Bob is never told to leave the spectator mode, neither with what comes with his join nor
/// later.
async fn stays_spectator(bob: &mut TestClient) {
    let got = round_trip(bob, "Bob").await;
    assert!(!left_spectator(&got), "{got:?}");
    let leaves = |s: &Seen| matches!(s, Seen::GameMode(mode) if *mode != SPECTATOR);
    nothing_for(bob, 500, leaves).await;
}

#[tokio::test]
async fn a_hardcore_death_leaves_a_spectator_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = scene::start(&config(&path, true), "stone").await;
    let mut ann = killer(&instance).await;
    let (mut bob, hardcore) = back(&instance).await;
    assert!(hardcore);
    let got = seen_until(&mut bob, |_, got| left_spectator(got)).await;
    assert!(left_spectator(&got), "Bob plays survival: {got:?}");
    drop(bob);
    // Ann's client forgets the first Bob before the second one comes.
    let gone = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Removed(_)));
    assert!(gone(&others_until(&mut ann, gone).await));
    let mut bob = stand(&instance, "Bob", 0.5).await;
    scene::difficulty(&instance, "easy");
    // What this says comes after a change of the difficulty would.
    scene::tell(&instance, "Bob", "translate:test.done");
    let done = Fought::Translated("test.done()".to_owned());
    let told = fought_until(&mut bob, |got| got.contains(&done)).await;
    assert!(told.contains(&done), "{told:?}");
    assert!(
        !told.contains(&Fought::Difficulty(Difficulty::Easy)),
        "{told:?}"
    );
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let spectates = |got: &[Seen]| got.contains(&Seen::GameMode(SPECTATOR));
    let got = die_and_respawn(&mut ann, &mut bob, id, spectates).await;
    assert!(got.contains(&Seen::GameMode(SPECTATOR)), "{got:?}");
    drop(bob);
    instance.shutdown().await;

    // The save says hardcore now, so the config does not have to.
    let instance = scene::start(&config(&path, false), "stone").await;
    let (mut bob, hardcore) = back(&instance).await;
    assert!(hardcore);
    stays_spectator(&mut bob).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn who_leaves_dead_comes_back_as_a_spectator() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let instance = scene::start(&config(&path, true), "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let got = kill(&mut ann, &mut bob, id, died).await;
    assert!(died(&got), "{got:?}");
    drop(bob);
    online(&instance, 1).await;
    let (mut bob, _) = back(&instance).await;
    stays_spectator(&mut bob).await;
    instance.shutdown().await;
}
