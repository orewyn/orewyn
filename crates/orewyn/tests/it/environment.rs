//! The surroundings hurt a player as in vanilla: what its client is shown (issue #197).

use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::MoveFlags;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use common::building::{joined, passes, world};
use common::fights::no_fight_for;
use common::worlds::{fought_until, seen, seen_until};

pub(crate) mod inside;

/// A player on a stone floor whose top is at y = 63.
pub async fn standing(mode: &str) -> (Instance, TestClient) {
    let instance = scene::start(&world(mode, 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

pub async fn watch(client: &mut TestClient, ms: u64) -> Vec<Fought> {
    client.fought_in(Duration::from_millis(ms)).await.unwrap()
}

/// Watches until the health changed `count` times.
pub async fn hurt(client: &mut TestClient, count: usize) -> Vec<f32> {
    let mut health = Vec::new();
    for _ in 0..300 {
        health.extend(watch(client, 100).await.iter().filter_map(|f| match f {
            Fought::Health(h) => Some(*h),
            _ => None,
        }));
        if health.len() >= count {
            break;
        }
    }
    health.truncate(count);
    health
}

pub async fn stand_at(client: &mut TestClient, y: f64, on_ground: bool) {
    let flags = MoveFlags {
        on_ground,
        horizontal_collision: false,
    };
    let packet = MovePlayerPos {
        x: 0.5,
        y,
        z: 0.5,
        flags,
    };
    client.send_packet(&packet).await.unwrap();
}

pub async fn teleported(instance: &Instance, client: &mut TestClient, y: f64) {
    scene::teleport(instance, "Ann", [0.5, y, 0.5]);
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    let mut got = seen_until(client, |_, got| got.iter().any(moved)).await;
    // What else the command brings is read before the client confirms.
    got.extend(seen(client, 500).await);
    let id = got
        .iter()
        .find_map(|s| match s {
            Seen::Teleport { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no teleport: {got:?}"));
    client.confirm_teleport(id, (0.5, y, 0.5)).await.unwrap();
}

/// What a player loses to a block that is set where it stands.
pub async fn in_block(block: &str, hits: usize) -> Vec<f32> {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], block);
    let health = hurt(&mut ann, hits).await;
    instance.shutdown().await;
    health
}

#[tokio::test]
async fn a_long_fall_hurts_for_each_block_after_the_third() {
    let (instance, mut ann) = standing("survival").await;
    teleported(&instance, &mut ann, 73.0).await;
    stand_at(&mut ann, 68.0, false).await;
    watch(&mut ann, 100).await;
    stand_at(&mut ann, 63.0, true).await;
    assert_eq!(hurt(&mut ann, 1).await, [13.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn lava_takes_four_and_again_after_the_invulnerability() {
    assert_eq!(in_block("lava", 2).await, [16.0, 12.0]);
}

#[tokio::test]
async fn a_lava_cauldron_burns_as_lava_does() {
    let hurt = in_block("lava_cauldron", 2).await;
    assert_eq!(hurt, [16.0, 12.0]);
}

#[tokio::test]
async fn fire_takes_one_and_then_shows_on_the_player() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "fire");
    let shown = [
        Fought::Health(19.0),
        Fought::Health(18.0),
        Fought::Burning(true),
    ];
    let got = fought_until(&mut ann, |got| shown.iter().all(|f| got.contains(f))).await;
    assert!(got.contains(&Fought::Health(19.0)), "{got:?}");
    assert!(got.contains(&Fought::Health(18.0)), "{got:?}");
    assert!(got.contains(&Fought::Burning(true)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cactus_pricks() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [1, 62, 0], "sand");
    scene::block(&instance, [1, 63, 0], "cactus");
    ann.move_to(0.75, 63.0, 0.5).await.unwrap();
    assert_eq!(hurt(&mut ann, 2).await, [19.0, 18.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_around_the_head_suffocates() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 64, 0], "stone");
    assert_eq!(hurt(&mut ann, 2).await, [19.0, 18.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn glass_around_the_head_does_not_suffocate() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 64, 0], "glass");
    passes(&mut ann, [0, 64, 0], "glass").await;
    no_fight_for(&mut ann, 1000, |_| true).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_air_runs_out_under_water() {
    let (instance, mut ann) = standing("survival").await;
    scene::fill(&instance, [-2, 63, -2], [2, 64, 2], "water");
    let low = |f: &Fought| matches!(f, Fought::Air(a) if *a < 300);
    let got = fought_until(&mut ann, |got| got.iter().any(low)).await;
    let air = got.iter().any(low);
    assert!(air, "{got:?}");
    assert!(
        !got.iter().any(|f| matches!(f, Fought::Health(_))),
        "{got:?}"
    );
    no_fight_for(&mut ann, 1000, |f| matches!(f, Fought::Health(_))).await;
    assert_eq!(hurt(&mut ann, 1).await, [18.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn powder_snow_freezes_a_player() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "powder_snow");
    let freezes = |f: &Fought| matches!(f, Fought::Frozen(t) if *t > 0);
    let got = fought_until(&mut ann, |got| got.iter().any(freezes)).await;
    let cold = got.iter().any(freezes);
    assert!(cold, "{got:?}");
    assert_eq!(hurt(&mut ann, 1).await, [19.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_void_takes_four() {
    let (instance, mut ann) = standing("survival").await;
    // Not `teleported`: it drops what the client reads until it confirms, hits and all.
    scene::teleport(&instance, "Ann", [0.5, -130.0, 0.5]);
    assert_eq!(hurt(&mut ann, 2).await, [16.0, 12.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_falling_anvil_hurts() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 72, 0], "anvil");
    // Nine blocks: two for each after the first.
    assert_eq!(hurt(&mut ann, 1).await, [4.0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_creative_player_is_not_hurt() {
    let (instance, mut ann) = standing("creative").await;
    scene::block(&instance, [0, 63, 0], "lava");
    passes(&mut ann, [0, 63, 0], "lava").await;
    no_fight_for(&mut ann, 1000, |f| matches!(f, Fought::Health(_))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn lava_kills_in_the_end() {
    let (instance, mut ann) = standing("survival").await;
    scene::block(&instance, [0, 63, 0], "lava");
    let lava = |f: &Fought| matches!(f, Fought::Died(m) if m == "death.attack.lava(Ann)");
    let got = fought_until(&mut ann, |got| got.iter().any(lava)).await;
    let died = got.iter().any(lava);
    assert!(died, "{got:?}");
    instance.shutdown().await;
}
