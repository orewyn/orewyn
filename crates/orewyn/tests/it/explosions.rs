//! TNT and explosions as a client sees them (issue #202): what lights TNT, what it takes,
//! whom it hurts, and a plugin that protects blocks from it.

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::time::Duration;

use crate::common;
use common::building::{HOTBAR, assert_blocks, item, joined, providers, start, state, world};
use common::clients::only;
use common::craters;
use common::logs;
use common::plugins;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Fought, Other, TestClient};

mod knockback;

/// What the client is told in the time that a fuse burns and a little more.
async fn blast(client: &mut TestClient) -> Vec<Other> {
    client.others_in(Duration::from_secs(8)).await.unwrap()
}

/// Where each explosion was, how strong and how many positions it took.
fn exploded(got: &[Other]) -> Vec<((f64, f64, f64), f32, i32)> {
    got.iter()
        .filter_map(|o| match o {
            Other::Exploded {
                center,
                radius,
                blocks,
            } => Some((*center, *radius, *blocks)),
            _ => None,
        })
        .collect()
}

/// The ID of `tnt` in the entity type registry.
const TNT: i32 = 138;

/// The primed TNT that appeared and went again.
fn came_and_went(got: &[Other]) -> usize {
    let gone = |id: i32| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
    };
    got.iter()
        .filter(|o| matches!(o, Other::Spawned { id, kind: TNT, .. } if gone(*id)))
        .count()
}

#[tokio::test]
async fn flint_and_steel_lights_tnt_that_takes_the_ground() {
    let instance = start(&world("creative", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 4 tnt");
    ann.set_creative_slot(HOTBAR, item("flint_and_steel"))
        .await
        .unwrap();
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    ann.use_item_on([0, 63, 4], BlockFace::Up, 1).await.unwrap();
    let got = blast(&mut ann).await;
    let [(center, radius, blocks)] = exploded(&got)[..] else {
        panic!("{got:?}");
    };
    assert!((center.2 - 4.5).abs() < 1.0, "{center:?}");
    assert!((radius - 4.0).abs() < f32::EPSILON && blocks > 0, "{got:?}");
    assert_eq!(came_and_went(&got), 1, "{got:?}");
    assert_blocks(&ann, &[([0, 63, 4], Some(0)), ([0, 62, 4], Some(0))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn redstone_primes_tnt_which_hurts_pushes_and_primes_more() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 5 tnt");
    instance.command("setblock 0 63 7 tnt");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    instance.command("setblock 1 63 5 redstone_block");
    // One stream for the damage and both explosions: the first TNT's, and the shorter
    // fuse of the one it primes.
    let got = ann.fought_in(Duration::from_secs(8)).await.unwrap();
    let hurt = got
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if *h < 20.0));
    assert!(hurt, "{got:?}");
    let explosions = got.iter().filter(|f| **f == Fought::Exploded).count();
    assert_eq!(explosions, 2, "{got:?}");
    assert_blocks(&ann, &[([0, 63, 5], Some(0)), ([0, 63, 7], Some(0))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn tnt_that_may_not_explode_stays() {
    let instance = start(&world("creative", 0.5, None), "dirt").await;
    instance.command("gamerule tnt_explodes false");
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 4 tnt");
    instance.command("setblock 1 63 4 redstone_block");
    let got = blast(&mut ann).await;
    assert!(exploded(&got).is_empty(), "{got:?}");
    assert_blocks(&ann, &[([0, 63, 4], state("tnt"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_keeps_blocks_from_an_explosion() {
    logs::capture();
    // `test:hands` cancels explosions of blocks at x < 0.
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("dirt"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 5 tnt");
    instance.command("setblock 1 63 5 redstone_block");
    let got = blast(&mut ann).await;
    assert_eq!(exploded(&got).len(), 1, "{got:?}");
    assert_blocks(&ann, &[([0, 62, 5], Some(0)), ([-1, 62, 5], state("dirt"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn primed_tnt_is_saved_and_explodes_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 5 tnt");
    instance.command("setblock 1 63 5 redstone_block");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "dirt").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = blast(&mut ann).await;
    assert_eq!(exploded(&got).len(), 1, "{got:?}");
    assert_eq!(came_and_went(&got), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_tnt_decay_rule_decides_whether_loot_is_lost() {
    for decay in [false, true] {
        let instance = start(&world("creative", 0.5, None), "dirt").await;
        instance.command(&format!("gamerule tnt_explosion_drop_decay {decay}"));
        let mut ann = joined(&instance, "Ann").await;
        let before = craters::ground_around(&ann, [0, 8], "dirt");
        instance.command("setblock 0 63 8 tnt");
        instance.command("setblock 1 63 8 redstone_block");
        let got = blast(&mut ann).await;
        let taken = before - craters::ground_around(&ann, [0, 8], "dirt");
        craters::assert_loot(&got, taken, "dirt", decay);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn breaking_unstable_tnt_primes_it_except_in_creative() {
    for (mode, blasts) in [("survival", 1), ("creative", 0)] {
        let instance = start(&world(mode, 0.5, None), "dirt").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command("setblock 0 63 4 tnt[unstable=true]");
        ann.others_in(Duration::from_millis(500)).await.unwrap();
        ann.dig(
            PlayerActionKind::StartDestroyBlock,
            [0, 63, 4],
            BlockFace::Up,
            1,
        )
        .await
        .unwrap();
        let got = blast(&mut ann).await;
        assert_eq!(exploded(&got).len(), blasts, "{mode} {got:?}");
        assert_eq!(came_and_went(&got), blasts, "{mode} {got:?}");
        assert_blocks(&ann, &[([0, 63, 4], Some(0))]);
        instance.shutdown().await;
    }
}
