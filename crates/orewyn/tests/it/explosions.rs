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
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Fought, Other, TestClient};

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

/// How fast the push of the first explosion in `got` is across the ground.
fn pushed(got: &[Fought], who: Option<i32>) -> f64 {
    let mut after = got.iter().skip_while(|f| **f != Fought::Exploded);
    let push = after.find_map(|f| match *f {
        Fought::Impulse { velocity, .. } if who.is_none() => Some(velocity),
        Fought::Velocity { id, velocity } if who == Some(id) => Some(velocity),
        _ => None,
    });
    let (x, _, z) = push.unwrap_or_else(|| panic!("no push: {got:?}"));
    x.hypot(z)
}

#[tokio::test]
async fn blast_protection_shortens_the_push_of_a_player() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("give Ann diamond_chestplate[enchantments={blast_protection:4}]");
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    // A right click puts the chestplate on.
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    instance.command("setblock 0 63 6 tnt");
    instance.command("setblock 1 63 6 redstone_block");
    let (armored, bare) = tokio::join!(
        ann.fought_in(Duration::from_secs(8)),
        bob.fought_in(Duration::from_secs(8))
    );
    let (armored, bare) = (
        pushed(&armored.unwrap(), None),
        pushed(&bare.unwrap(), None),
    );
    // Level IV takes 4 times 0.15 of the push.
    assert!((armored / bare - 0.4).abs() < 0.01, "{armored} {bare}");
    instance.shutdown().await;
}

#[tokio::test]
async fn blast_protection_shortens_the_push_of_a_mob() {
    let instance = start(&world("creative", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    // The TNT's fuse is 4 seconds; the zombies come late, so that they do not walk far.
    instance.command("setblock 0 63 8 tnt");
    instance.command("setblock 0 62 8 redstone_block");
    ann.others_in(Duration::from_millis(3300)).await.unwrap();
    let armor = "equipment:{chest:{id:\"diamond_chestplate\",components:{\"minecraft:enchantments\":{\"minecraft:blast_protection\":4}}}}";
    instance.command(&format!("summon zombie -5.5 63 8.5 {{IsBaby:0b,{armor}}}"));
    instance.command("summon zombie 6.5 63 8.5 {IsBaby:0b}");
    let seen = ann.others_in(Duration::from_millis(200)).await.unwrap();
    let zombie = |east: bool| {
        seen.iter().find_map(|o| match *o {
            Other::Spawned { id, position, .. } if (position.0 > 0.5) == east => Some(id),
            _ => None,
        })
    };
    let (armored, bare) = (zombie(false).unwrap(), zombie(true).unwrap());
    let got = ann.fought_in(Duration::from_secs(2)).await.unwrap();
    let (armored, bare) = (pushed(&got, Some(armored)), pushed(&got, Some(bare)));
    // Walking adds a little to the 0.4 that is left of the push.
    assert!(armored < bare * 0.7, "{armored} {bare}: {got:?}");
    instance.shutdown().await;
}
