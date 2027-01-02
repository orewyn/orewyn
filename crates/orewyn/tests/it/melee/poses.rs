//! The box that an attack finds follows the pose of the target (issue #2510).

use crate::common::building::handled;
use crate::common::fights::{fought_for_ticks, no_fight_for};
use crate::common::scene;
use crate::common::scene_fight;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::{Duel, duel_on, fought, is_health};
use crate::bows::shoot;
use crate::common::beds::SLEEPING;
use crate::common::building::{joined, world};
use crate::common::plugins;
use crate::common::setups::start_plugins;
use crate::common::worlds::others_until;
use crate::enchanted_tools::{ann, equip};

const SWIMMING: u8 = 3;
const SPIN_ATTACK: u8 = 4;
/// Riptide in the enchantment registry, and the first hotbar slot of the window.
const RIPTIDE: i32 = 32;
const HAND: i16 = 36;

/// A world with vanilla's physics and beds, with its floor at y = 63.
async fn survival() -> Instance {
    let config = world("survival", 0.5, None) + "physics = \"vanilla:physics\"\n";
    scene::start(&config, "stone").await
}

async fn survival_duel() -> Duel {
    duel_on(survival().await, 63.0).await
}

/// Waits until Ann sees Bob take `pose`.
async fn sees_pose(client: &mut TestClient, pose: u8) {
    let posed = |o: &Other| matches!(o, Other::Posed { pose: p, .. } if *p == pose);
    let got = others_until(client, |got| got.iter().any(posed)).await;
    assert!(got.iter().any(posed), "{got:?}");
}

/// Expects that Ann, standing at `x` and `z`, does not hit Bob.
async fn misses_from(mut d: Duel, x: f64, z: f64) {
    // A command, since physics refuses a step this long.
    scene::teleport(&d.instance, "Ann", [x, 63.0, z]);
    scene_fight::done(&d.instance, &mut d.ann).await;
    fought_for_ticks(&d.instance, &mut d.bob, 2).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    handled(&mut d.ann).await;
    no_fight_for(&mut d.bob, 600, is_health).await;
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_passes_over_a_swimming_player() {
    let mut d = survival_duel().await;
    scene::block(&d.instance, [2, 63, 0], "water");
    d.bob.sprint(true).await.unwrap();
    sees_pose(&mut d.ann, SWIMMING).await;
    // 5.95 from the eyes to a standing box, 6.04 to a swimming one; the reach is 6.
    misses_from(d, 8.25, 0.5).await;
}

#[tokio::test]
async fn a_hit_passes_over_a_sleeping_player() {
    // The plugin puts Bob to bed: Orewyn takes no click on a bed.
    let dir = plugins::package_of("orewyn_test_napper");
    let config = world("survival", 0.5, None) + "physics = \"vanilla:physics\"\n";
    let mut d = duel_on(start_plugins(&scene::add(dir.clone()), &config).await, 63.0).await;
    scene::block(&d.instance, [2, 63, 1], "red_bed[facing=south,part=foot]");
    scene::block(&d.instance, [2, 63, 2], "red_bed[facing=south,part=head]");
    scene::time(&d.instance, 13_000);
    scene_fight::done(&d.instance, &mut d.bob).await;
    d.bob.command("nap lie").await.unwrap();
    sees_pose(&mut d.ann, SLEEPING).await;
    // 5.9 from the eyes to a standing box, 6.1 to a sleeping one.
    misses_from(d, 8.7, 2.5).await;
}

#[tokio::test]
async fn a_hit_passes_over_a_crawling_player() {
    let mut d = survival_duel().await;
    // A ceiling one block above the floor, too low to stand or to sneak under.
    scene::block(&d.instance, [1, 64, 0], "stone");
    scene::block(&d.instance, [2, 64, 0], "stone");
    sees_pose(&mut d.ann, SWIMMING).await;
    // The same distances as to a swimming player.
    misses_from(d, 8.25, 0.5).await;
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
    let spawn = |o: &Other| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    };
    let got = others_until(&mut hitter, |got| got.iter().any(|o| spawn(o).is_some())).await;
    let spinner_seen = got.iter().find_map(spawn);
    equip(&instance, &mut spinner, HAND, "trident", (RIPTIDE, 1), 0).await;
    scene::block(&instance, [0, 63, 0], "water");
    let got = scene_fight::done(&instance, &mut spinner.client).await;
    spinner.take(got);
    fought(&mut spinner.client).await;
    shoot(&mut spinner.client, (-90.0, 0.0), 700).await;
    // The spin lasts a second, so the hit follows as soon as the pose shows.
    sees_pose(&mut hitter, SPIN_ATTACK).await;
    hitter
        .attack(spinner_seen.expect("sees Ann"))
        .await
        .unwrap();
    handled(&mut hitter).await;
    no_fight_for(&mut spinner.client, 600, is_health).await;
    instance.shutdown().await;
}
