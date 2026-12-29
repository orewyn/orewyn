//! The push of an explosion, which Blast Protection shortens (issue #2862).

use std::time::Duration;

use crate::common::building::{joined, start, world};
use crate::common::clock::InGame;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other};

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
