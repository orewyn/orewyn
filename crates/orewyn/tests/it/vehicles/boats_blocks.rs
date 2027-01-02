//! A boat breaks the lily pads that it reaches into, and takes no harm from a fall, as in
//! vanilla (issue #2871).

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use super::boats::{pool, riders, set_on_water};
use crate::common::building::{joined, passes, start, state_of, world};
use crate::common::scene::{self, Stage as _};
use crate::common::worlds::{others_until, stays};
use crate::minecarts::{removed, spawned};

/// Half the width of a boat.
const HALF: f64 = 0.6875;

#[allow(clippy::cast_possible_truncation, reason = "a block coordinate")]
fn block(v: f64) -> i32 {
    v.floor() as i32
}

#[tokio::test]
async fn a_boat_breaks_the_lily_pads_that_it_reaches_into() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "oak_boat").await;
    assert!(at.1 + 0.5625 > 63.0, "the boat reaches the pads: {at:?}");
    let z = block(at.2);

    // A pad in the boat breaks into its item, though nobody steers.
    let inside = [block(at.0), 63, z];
    instance.command(&format!("setblock {} 63 {z} lily_pad", inside[0]));
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    passes(&mut ann, inside, "air").await;

    // So does one that the driver rows against.
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    let ahead = [block(at.0) + 3, 63, z];
    instance.command(&format!("setblock {} 63 {z} lily_pad", ahead[0]));
    passes(&mut ann, ahead, "lily_pad").await;
    let against = f64::from(ahead[0]) - HALF + 0.06;
    ann.move_vehicle((against, at.1, at.2), -90.0)
        .await
        .unwrap();
    passes(&mut ann, ahead, "air").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_boat_breaks_the_lily_pads_on_its_way_and_none_when_it_teleports() {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "oak_boat").await;
    let z = block(at.2);
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(&mut ann, |got| riders(got, boat).is_some()).await;

    // One move takes the boat from before the pad to past it. It rises, so that the pad
    // does not stop it.
    let between = [block(at.0) + 2, 63, z];
    scene::block(&instance, between, "lily_pad");
    passes(&mut ann, between, "lily_pad").await;
    let beyond = f64::from(between[0]) + 1.0 + HALF + 0.1;
    ann.move_vehicle((beyond, at.1 + 0.7, at.2), -90.0)
        .await
        .unwrap();
    passes(&mut ann, between, "air").await;

    // A teleport back over where a pad lies goes no way.
    scene::block(&instance, between, "lily_pad");
    passes(&mut ann, between, "lily_pad").await;
    let back = format!("@e[type=oak_boat] {} {} {}", at.0, at.1, at.2);
    instance.arrange("teleport", &back);
    let pad = state_of("lily_pad");
    let [x, y, z] = between;
    stays(&mut ann, 500, |ann| ann.block_at(x, y, z) == pad).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn neither_a_boat_nor_its_rider_is_harmed_by_a_fall() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "oak_boat").await;
    instance.command(&format!("summon pig {} 63 {} {{NoAI:1b}}", at.0, at.2));
    let got = others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    let pig = riders(&got, boat).unwrap()[0];

    instance.command("tp @e[type=oak_boat] -2.5 90 0.5");
    let landed = |got: &[Other]| {
        got.iter().any(
            |o| matches!(o, Other::Moved { id, position, .. } if *id == boat && (position.1 - 63.0).abs() < 1.0e-6),
        )
    };
    let mut got = others_until(&mut ann, landed).await;
    assert!(landed(&got), "{got:?}");
    // What the landing did comes before what a later command does.
    instance.command("summon pig -2.5 63 3.5 {NoAI:1b}");
    got.extend(others_until(&mut ann, |got| !spawned(got).is_empty()).await);
    let harmed = |o: &Other| matches!(o, Other::Damaged(id) if *id == boat || *id == pig);
    assert!(!got.iter().any(harmed), "{got:?}");
    assert!(!removed(&got, boat) && !removed(&got, pig), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "nothing dropped: {got:?}");
    instance.shutdown().await;
}
