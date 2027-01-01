//! Players throw snowballs and ender pearls, and both clients see what they do (issue #642).

use crate::common::answers::seen_until;
use crate::common::fights::no_fight_for;
use crate::common::scene;
use crate::common::scene_fight;
use crate::common::worlds::{fought_until, no_others_for};
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

mod block_hits;
mod bullets;
mod thrown_damage;
mod wind_charge_hits;

use crate::bows::health;
use crate::common;
use common::building::{
    HOTBAR, handled, joined, passes, seen_until_ack, state, until_holds, world,
};
use common::worlds::{others_until, stays, until};

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with `held` in her hand and Bob a step to the east, both on the ground.
async fn pair(held: &str) -> (Instance, TestClient, TestClient) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;
    scene::stack(&instance, "Ann", held);
    let name = held.split(' ').next().unwrap_or(held);
    until_holds(&mut ann, HOTBAR, name).await;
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
    got.iter().filter(|o| thing(o)).count()
}

/// Something that is no player came into view.
pub(crate) fn thing(o: &Other) -> bool {
    matches!(o, Other::Spawned { .. })
}

fn removed(o: &Other) -> bool {
    matches!(o, Other::Removed(_))
}

/// The first velocity that the client was told of.
fn velocity(got: &[Fought]) -> Option<(f64, f64, f64)> {
    got.iter().find_map(|f| match f {
        Fought::Velocity { velocity, .. } => Some(*velocity),
        _ => None,
    })
}

/// Where a teleport takes the client.
fn landing(s: &Seen) -> Option<(f64, f64, f64)> {
    match s {
        Seen::Teleport { position, .. } => Some(*position),
        _ => None,
    }
}

#[tokio::test]
async fn a_snowball_knocks_a_player_back_without_damage() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    let both = |got: &[Fought]| health(got).is_some() && velocity(got).is_some();
    let got = fought_until(&mut bob, both).await;
    assert_eq!(health(&got), Some(20.0), "{got:?}");
    let pushed = velocity(&got);
    let (x, y, _) = pushed.unwrap_or_else(|| panic!("no knockback: {got:?}"));
    assert!(x > 0.3 && y > 0.3, "{pushed:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn another_player_sees_a_thrown_snowball() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    // North, away from Bob, and up.
    throw(&mut ann, (180.0, -30.0), 1).await;
    let got = others_until(&mut bob, |got| spawned(got) >= 1).await;
    assert_eq!(spawned(&got), 1, "{got:?}");
    no_others_for(&mut bob, 600, thing).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_pearl_takes_its_thrower_there_and_hurts_them() {
    let (instance, mut ann, mut bob) = pair("ender_pearl 16").await;
    // North, away from Bob. A second throw within a second does nothing.
    throw(&mut ann, (180.0, -10.0), 1).await;
    throw(&mut ann, (180.0, -10.0), 2).await;
    let mut got = seen_until_ack(&mut ann, 2).await;
    let thrown = others_until(&mut bob, |got| spawned(got) >= 1).await;
    assert_eq!(spawned(&thrown), 1, "{thrown:?}");
    no_others_for(&mut bob, 100, thing).await;
    if got.iter().find_map(landing).is_none() {
        let landed = |got: &[Seen]| got.iter().find_map(landing).is_some();
        got.extend(seen_until(&mut ann, landed).await);
    }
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
    seen_until_ack(&mut ann, 1).await;
    // Far from the pearl, with no other player near it but Bob.
    scene::teleport(&instance, "Ann", [5000.0, 63.0, 5000.0]);
    scene::teleport(&instance, "Bob", [5000.0, 63.0, 5000.0]);
    let back = |s: &Seen| landing(s).is_some_and(|(x, _, z)| x.abs() < 100.0 && z.abs() < 100.0);
    let got = seen_until(&mut ann, |got| got.iter().any(back)).await;
    assert!(got.iter().any(back), "the pearl did not land: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn pvp_off_spares_a_player_the_knockback_of_a_snowball() {
    let (instance, mut ann, mut bob) = pair("snowball 16").await;
    scene::gamerule(&instance, "pvp", false);
    scene_fight::done(&instance, &mut ann).await;
    throw(&mut ann, (EAST, 0.0), 1).await;
    // It may hit him in the tick that throws it, so that nobody sees it fly.
    seen_until_ack(&mut ann, 1).await;
    no_fight_for(&mut bob, 600, |f| {
        matches!(f, Fought::Health(_) | Fought::Velocity { .. })
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn projectiles_break_a_decorated_pot_only_while_the_rule_holds() {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::block(&instance, [0, 64, 3], "decorated_pot");
    scene::stack(&instance, "Ann", "snowball 2");
    until_holds(&mut ann, HOTBAR, "snowball").await;
    passes(&mut ann, [0, 64, 3], "decorated_pot").await;
    let pot = ann.block_at(0, 64, 3);
    for (sequence, breaks) in [(1, false), (2, true)] {
        scene::gamerule(&instance, "projectiles_can_break_blocks", breaks);
        scene_fight::done(&instance, &mut ann).await;
        // Due south, level: it falls little over two and a half blocks.
        throw(&mut ann, (0.0, 0.0), sequence).await;
        if breaks {
            passes(&mut ann, [0, 64, 3], "air").await;
        } else {
            let flown = others_until(&mut ann, |got| got.iter().any(removed)).await;
            assert!(flown.iter().any(removed), "{flown:?}");
            stays(&mut ann, 1500, |c| c.block_at(0, 64, 3) == pot).await;
        }
        let left = ann.block_at(0, 64, 3);
        assert_eq!(left == pot, !breaks, "{left:?}");
    }
    assert_eq!(ann.block_at(0, 64, 3), state("air"));
    instance.shutdown().await;
}
