//! A charged anchor that explodes, as a client sees it.

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use crate::common;
use common::beds::{HEAD, stand};
use common::building::{passes, state_of, world};
use common::craters;
use common::worlds::{fought_until, watch};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use super::ANCHOR;

/// What Bob sees of others as his anchor explodes: it has gone, and all that the tick of the
/// blast dropped is there.
async fn blast(instance: &Instance, bob: &mut TestClient) -> Vec<Other> {
    let deadline = clock::now() + common::movement::PATIENCE;
    let mut got = Vec::new();
    while bob.block_at(2, 63, 0) == state_of(ANCHOR) && clock::now() < deadline {
        got.extend(bob.others_for(Duration::from_millis(100)).await.unwrap());
    }
    got.extend(watch(instance, bob, |_| true).await);
    got
}

#[tokio::test]
async fn the_block_decay_rule_decides_whether_an_anchors_blast_loses_loot() {
    for decay in [false, true] {
        let instance = scene::start(&world("survival", 8.5, None), "stone").await;
        scene::gamerule(&instance, "block_explosion_drop_decay", decay);
        let mut bob = stand(&instance, "Bob", 0.5).await;
        craters::cleared(&instance, &mut bob).await;
        scene::block(&instance, [2, 63, 0], ANCHOR);
        passes(&mut bob, HEAD, ANCHOR).await;
        let before = craters::ground_around(&bob, [2, 0], "stone");
        bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
        let got = blast(&instance, &mut bob).await;
        let taken = before - craters::ground_around(&bob, [2, 0], "stone");
        craters::assert_loot(&got, taken, "cobblestone", decay);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn an_anchor_outside_the_nether_explodes_sets_fire_and_kills_by_design() {
    let instance = scene::start(&world("survival", 8.5, None), "stone").await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    // The floor of this world is the anchor's level: make room above the stone below.
    scene::fill(&instance, [-3, 63, -5], [7, 64, 5], "air");
    scene::block(&instance, [2, 63, 0], ANCHOR);
    passes(&mut bob, HEAD, ANCHOR).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let died = "death.attack.badRespawnPoint.message\
                (Bob,chat.square_brackets(death.attack.badRespawnPoint.link()))";
    let died = Fought::Died(died.to_owned());
    let got = fought_until(&mut bob, |got| got.contains(&died)).await;
    assert!(got.contains(&died), "{got:?}");
    // The blocks of the blast come before what is said after it.
    scene::tell(&instance, "Bob", "translate:test.done");
    let done = Fought::Translated("test.done()".to_owned());
    let told = fought_until(&mut bob, |got| got.contains(&done)).await;
    assert!(told.contains(&done), "{told:?}");
    assert_ne!(bob.block_at(2, 63, 0), state_of(ANCHOR));
    // A third of the places over solid ground burn, so some do in a radius of five.
    let fire = state_of("fire");
    let burns = (-3..8).any(|x| (-5..6).any(|z| bob.block_at(x, 63, z) == fire));
    assert!(burns, "no fire around the anchor");
    instance.shutdown().await;
}
