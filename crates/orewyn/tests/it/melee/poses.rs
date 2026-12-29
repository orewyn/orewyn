//! The box that an attack finds follows the pose of the target (issue #2510).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, TestClient};

use super::{Duel, duel_on, fought, health};
use crate::bows::shoot;
use crate::common::beds::SLEEPING;
use crate::common::building::{joined, start, world};
use crate::common::worlds::seen;
use crate::enchanted_tools::{ann, equip};

const SWIMMING: u8 = 3;
const SPIN_ATTACK: u8 = 4;
/// Riptide in the enchantment registry, and the first hotbar slot of the window.
const RIPTIDE: i32 = 32;
const HAND: i16 = 36;

/// A world with vanilla's physics and beds, with its floor at y = 63.
async fn survival() -> Instance {
    let config = world("survival", 0.5, None) + "physics = \"vanilla:physics\"\n";
    start(&config, "stone").await
}

async fn survival_duel() -> Duel {
    duel_on(survival().await, 63.0).await
}

/// Waits until Ann sees Bob take `pose`.
async fn sees_pose(client: &mut TestClient, pose: u8) {
    let got = client.others_for(Duration::from_millis(500)).await.unwrap();
    let posed = |o: &Other| matches!(o, Other::Posed { pose: p, .. } if *p == pose);
    assert!(got.iter().any(posed), "{got:?}");
}

/// Ann, standing at `x` and `z`, hits Bob. What Bob's health says.
async fn hit_from(mut d: Duel, x: f64, z: f64) -> Vec<f32> {
    // A command, since physics refuses a step this long.
    d.instance.command(&format!("tp Ann {x} 63 {z}"));
    d.ann.others_for(Duration::from_millis(300)).await.unwrap();
    fought(&mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let left = health(&fought(&mut d.bob).await);
    d.instance.shutdown().await;
    left
}

#[tokio::test]
async fn a_hit_passes_over_a_swimming_player() {
    let mut d = survival_duel().await;
    d.instance.command("setblock 2 63 0 water");
    d.bob.sprint(true).await.unwrap();
    sees_pose(&mut d.ann, SWIMMING).await;
    // 5.95 from the eyes to a standing box, 6.04 to a swimming one; the reach is 6.
    assert_eq!(hit_from(d, 8.25, 0.5).await, Vec::<f32>::new());
}

#[tokio::test]
async fn a_hit_passes_over_a_sleeping_player() {
    let mut d = survival_duel().await;
    d.instance
        .command("setblock 2 63 1 red_bed[facing=south,part=foot]");
    d.instance
        .command("setblock 2 63 2 red_bed[facing=south,part=head]");
    d.instance.command("time set night");
    seen(&mut d.bob, 300).await;
    d.bob
        .use_item_on([2, 63, 2], BlockFace::Up, 1)
        .await
        .unwrap();
    sees_pose(&mut d.ann, SLEEPING).await;
    // 5.9 from the eyes to a standing box, 6.1 to a sleeping one.
    assert_eq!(hit_from(d, 8.7, 2.5).await, Vec::<f32>::new());
}

#[tokio::test]
async fn a_hit_passes_over_a_crawling_player() {
    let mut d = survival_duel().await;
    // A ceiling one block above the floor, too low to stand or to sneak under.
    d.instance.command("setblock 1 64 0 stone");
    d.instance.command("setblock 2 64 0 stone");
    sees_pose(&mut d.ann, SWIMMING).await;
    // The same distances as to a swimming player.
    assert_eq!(hit_from(d, 8.25, 0.5).await, Vec::<f32>::new());
}

#[tokio::test]
async fn a_hit_passes_over_a_spinning_player() {
    let instance = survival().await;
    // The hitter joins first, so that they are told of Ann's spawn after their join.
    let mut hitter = joined(&instance, "Bob").await;
    let mut spinner = ann(&instance).await;
    spinner.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    // 5.95 from the eyes to a standing box, 6.04 to a spinning one.
    hitter.move_to(6.75, 63.0, 0.5).await.unwrap();
    let got = hitter.others_for(Duration::from_millis(800)).await.unwrap();
    let spinner_seen = got.iter().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    });
    equip(&instance, &mut spinner, HAND, "trident", (RIPTIDE, 1), 0).await;
    instance.command("setblock 0 63 0 water");
    spinner.wait(300).await;
    fought(&mut spinner.client).await;
    shoot(&mut spinner.client, (-90.0, 0.0), 700).await;
    // The spin lasts a second, so the hit follows as soon as the pose shows.
    sees_pose(&mut hitter, SPIN_ATTACK).await;
    hitter
        .attack(spinner_seen.expect("sees Ann"))
        .await
        .unwrap();
    let left = health(&fought(&mut spinner.client).await);
    assert_eq!(left, Vec::<f32>::new());
    instance.shutdown().await;
}
