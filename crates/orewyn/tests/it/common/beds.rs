//! Setup of the tests of beds and respawn anchors.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use std::time::Duration;

use crate::common;
use common::building::joined;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// The head of the bed that `bed` lays, a step east of the player's spawn.
pub const HEAD: [i32; 3] = [2, 63, 0];

pub fn bed(instance: &Instance, kind: &str) {
    instance.command(&format!("setblock 1 63 0 {kind}[facing=east,part=foot]"));
    instance.command(&format!("setblock 2 63 0 {kind}[facing=east,part=head]"));
}

pub async fn stand(instance: &Instance, name: &str, z: f64) -> TestClient {
    let mut client = joined(instance, name).await;
    client.move_to(0.5, 63.0, z).await.unwrap();
    seen(&mut client, 300).await;
    client
}

pub fn said(got: &[Seen], line: &str) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::Message(t) | Seen::ActionBar(t) if t == line))
}

pub fn teleported(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().rev().find_map(|s| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    })
}

/// Walks around the bed or the anchor to where Ann can reach.
pub async fn walk_to_ann(bob: &mut TestClient) {
    for (x, z) in [(0.5, 3.5), (5.5, 3.5), (5.5, 0.5)] {
        bob.move_to(x, 63.0, z).await.unwrap();
    }
}

/// The poses that the client was shown for entity `id`, or for any when `None`.
pub fn poses(got: &[Other]) -> Vec<u8> {
    got.iter()
        .filter_map(|o| match o {
            Other::Posed { pose, .. } => Some(*pose),
            _ => None,
        })
        .collect()
}

pub const SLEEPING: u8 = 2;

/// Ann joins with a sword. She joins before Bob, so that her client is told of him.
pub async fn killer(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    ann
}

/// Bob as Ann's client numbers it, from what it was told lately.
pub async fn target(ann: &mut TestClient) -> Option<i32> {
    spawned(&ann.others_for(Duration::from_millis(700)).await.unwrap())
}

pub fn spawned(others: &[Other]) -> Option<i32> {
    others.iter().rev().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    })
}

/// Kills Bob with Ann's sword and lets Bob respawn; returns what Bob saw.
pub async fn die_and_respawn(
    ann: &mut TestClient,
    bob: &mut TestClient,
    bob_seen: i32,
) -> Vec<Seen> {
    // Three blows kill; a fourth makes up for one that came too soon to count.
    for _ in 0..4 {
        ann.attack(bob_seen).await.unwrap();
        bob.fought_for(Duration::from_millis(800)).await.unwrap();
    }
    bob.respawn().await.unwrap();
    seen(bob, 1_500).await
}
