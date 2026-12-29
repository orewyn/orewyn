//! Players throw snowballs and ender pearls, and both clients see what they do (issue #642).

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

mod block_hits;
mod thrown_damage;
mod wind_charge_hits;

use crate::common;
use common::building::{joined, start, state, world};
use common::worlds::{seen, until};

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with `held` in her hand and Bob a step to the east, both on the ground.
async fn pair(held: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    instance.command(&format!("give Ann {held}"));
    ann.others_in(Duration::from_millis(600)).await.unwrap();
    bob.others_in(Duration::from_millis(300)).await.unwrap();
    (instance, ann, bob)
}

pub(crate) async fn throw(client: &mut TestClient, look: (f32, f32), sequence: i32) {
    client
        .use_item(InteractionHand::MainHand, look, sequence)
        .await
        .unwrap();
}

/// How many things that are no player came into view.
fn spawned(got: &[Other]) -> usize {
    let thing = |o: &&Other| matches!(o, Other::Spawned { .. });
    got.iter().filter(thing).count()
}

#[tokio::test]
async fn a_snowball_knocks_a_player_back_without_damage() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    let got = bob.fought_in(Duration::from_millis(600)).await.unwrap();
    let health = got.iter().find_map(|f| match f {
        Fought::Health(h) => Some(*h),
        _ => None,
    });
    assert_eq!(health, Some(20.0), "{got:?}");
    let pushed = got.iter().find_map(|f| match f {
        Fought::Velocity { velocity, .. } => Some(*velocity),
        _ => None,
    });
    let (x, y, _) = pushed.unwrap_or_else(|| panic!("no knockback: {got:?}"));
    assert!(x > 0.3 && y > 0.3, "{pushed:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn another_player_sees_a_thrown_snowball() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    // North, away from Bob, and up.
    throw(&mut ann, (180.0, -30.0), 1).await;
    let got = bob.others_in(Duration::from_millis(600)).await.unwrap();
    assert_eq!(spawned(&got), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_pearl_takes_its_thrower_there_and_hurts_them() {
    let (instance, mut ann, mut bob) = pair("ender_pearl 16").await;
    // North, away from Bob. A second throw within a second does nothing.
    throw(&mut ann, (180.0, -10.0), 1).await;
    throw(&mut ann, (180.0, -10.0), 2).await;
    let got = bob.others_in(Duration::from_millis(100)).await.unwrap();
    assert_eq!(spawned(&got), 1, "{got:?}");
    let landing = |s: &Seen| match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    };
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().find_map(landing).is_some()).await;
    let to = got.iter().find_map(landing);
    let (_, y, z) = to.unwrap_or_else(|| panic!("no teleport: {got:?}"));
    assert!(z < -5.0 && (62.9..64.0).contains(&y), "{to:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_landing_of_a_pearl_costs_five_health() {
    let (instance, mut ann, _bob) = pair("ender_pearl 16").await;
    throw(&mut ann, (180.0, -10.0), 1).await;
    let hurt = Fought::Health(15.0);
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let got = until(&mut ann, read, |got| got.contains(&hurt)).await;
    assert!(got.contains(&hurt), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pearl_lands_after_its_thrower_is_taken_far_away() {
    let (instance, mut ann, _bob) = pair("ender_pearl 16").await;
    // Almost straight up, so that it flies for longer than one ticket lasts.
    throw(&mut ann, (180.0, -85.0), 1).await;
    ann.others_in(Duration::from_millis(200)).await.unwrap();
    // Far from the pearl, with no other player near it but Bob.
    instance.command("tp Ann 5000 63 5000");
    instance.command("tp Bob 5000 63 5000");
    let got = seen(&mut ann, 8000).await;
    let back = got.iter().any(|s| {
        matches!(s, Seen::Teleport { position: (x, _, z), .. } if x.abs() < 100.0 && z.abs() < 100.0)
    });
    assert!(back, "the pearl did not land: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn pvp_off_spares_a_player_the_knockback_of_a_snowball() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    instance.command("gamerule pvp false");
    throw(&mut ann, (EAST, 0.0), 1).await;
    let got = bob.fought_in(Duration::from_millis(600)).await.unwrap();
    let hit = got
        .iter()
        .any(|f| matches!(f, Fought::Health(_) | Fought::Velocity { .. }));
    assert!(!hit, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn projectiles_break_a_decorated_pot_only_while_the_rule_holds() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("setblock 0 64 3 decorated_pot");
    instance.command("give Ann snowball 2");
    seen(&mut ann, 600).await;
    let pot = ann.block_at(0, 64, 3);
    for (sequence, breaks) in [(1, false), (2, true)] {
        instance.command(&format!("gamerule projectiles_can_break_blocks {breaks}"));
        seen(&mut ann, 300).await;
        // Due south, level: it falls little over two and a half blocks.
        throw(&mut ann, (0.0, 0.0), sequence).await;
        seen(&mut ann, 1500).await;
        let left = ann.block_at(0, 64, 3);
        assert_eq!(left == pot, !breaks, "{left:?}");
    }
    assert_eq!(ann.block_at(0, 64, 3), state("air"));
    instance.shutdown().await;
}
