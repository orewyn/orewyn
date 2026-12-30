//! Setup of the tests of beds and respawn anchors.

use std::time::Duration;

use crate::common;
use common::building::joined;
use common::movement::PATIENCE;
use common::worlds::{entity_kind, others_until, seen, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};
use tokio::time::Instant;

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

/// Bob sets his spawn point with what is at [`HEAD`], and is told so.
pub async fn sets_spawn(bob: &mut TestClient) {
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen_until(bob, |_, got| said(got, "block.minecraft.set_spawn")).await;
}

/// Ann joins with a sword. She joins before Bob, so that her client is told of him.
pub async fn killer(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    ann
}

/// Bob as Ann's client numbers it, from what it was told lately; waits until it was.
pub async fn target(ann: &mut TestClient) -> Option<i32> {
    player(&others_until(ann, |got| player(got).is_some()).await)
}

/// The player that the client was told of last: a death also drops items.
pub fn player(others: &[Other]) -> Option<i32> {
    let kind_of_players = entity_kind("player");
    others.iter().rev().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == kind_of_players => Some(*id),
        _ => None,
    })
}

pub fn spawned(others: &[Other]) -> Option<i32> {
    others.iter().rev().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    })
}

/// Whether Bob's client was told that it died.
pub fn died(got: &[Fought]) -> bool {
    got.iter().any(|f| matches!(f, Fought::Died(_)))
}

/// Strikes Bob with Ann's sword until Bob's client has what `last` looks for; returns what it
/// was shown of the fight. A blow that comes too soon after the last one counts for little or
/// nothing, so a busy machine takes more blows.
pub async fn kill(
    ann: &mut TestClient,
    bob: &mut TestClient,
    bob_seen: i32,
    last: impl Fn(&[Fought]) -> bool,
) -> Vec<Fought> {
    let deadline = Instant::now() + PATIENCE;
    let mut got = Vec::new();
    while !last(&got) && Instant::now() < deadline {
        if !died(&got) {
            ann.attack(bob_seen).await.unwrap();
        }
        let time = Duration::from_millis(800);
        got.extend(bob.fought_for(time).await.unwrap());
    }
    got
}

/// Kills Bob with Ann's sword and lets Bob respawn; returns what Bob saw up to the respawn and
/// until `shown` holds for it.
pub async fn die_and_respawn(
    ann: &mut TestClient,
    bob: &mut TestClient,
    bob_seen: i32,
    shown: impl Fn(&[Seen]) -> bool,
) -> Vec<Seen> {
    let fight = kill(ann, bob, bob_seen, died).await;
    assert!(died(&fight), "{fight:?}");
    bob.respawn().await.unwrap();
    let respawned = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Respawn { .. }));
    seen_until(bob, |_, got| respawned(got) && shown(got)).await
}
