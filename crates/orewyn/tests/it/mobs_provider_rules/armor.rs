//! The armour of a plugin's wolf (`test:herd`): its owner puts it on and repairs it, and it
//! takes the hits for the wolf until it is worn out.

use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::healing::{fetch, has, healths, hit, wait};
use crate::common::building::item;
use crate::common::clock::InGame;
use crate::common::mobs::herd_world;
use crate::common::worlds::no_others_for;
use crate::mobs_taming;

/// The number of the body slot in the equipment packet.
const BODY: u8 = 6;

/// Whether the client was last told that `mob` wears `item` on its body, or nothing.
fn wears(seen: &[Other], mob: i32, item: Option<i32>) -> bool {
    let told = seen.iter().rev().find_map(|o| match o {
        Other::Equipped { id, slots } if *id == mob => slots.iter().find(|s| s.0 == BODY),
        _ => None,
    });
    told.is_some_and(|s| s.1 == item)
}

/// Has Ann use what is in the hotbar slot `slot` on the wolf.
async fn offer(instance: &Instance, ann: &mut TestClient, wolf: i32, slot: u8) {
    ann.select_slot(slot.into()).await.unwrap();
    fetch(instance, ann).await;
    ann.use_entity(wolf, InteractionHand::MainHand)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_armor_of_a_wolf_takes_its_hits_and_is_repaired_with_a_scute() {
    let (instance, mut ann) = herd_world().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "diamond_sword", 1);
    // 4 of its 64 points are left, less than one hit of the sword takes.
    scene::give(&instance, "Ann", "wolf_armor[damage=60]", 1);
    scene::give(&instance, "Ann", "armadillo_scute", 1);
    let armor = Some(item("wolf_armor"));

    offer(&instance, &mut ann, wolf, 1).await;
    wait(&mut ann, |got| wears(got, wolf, armor)).await;
    // The scute gives 8 points back, so the armour outlasts the first hit.
    offer(&instance, &mut ann, wolf, 2).await;
    wait(&mut ann, |got| wears(got, wolf, armor)).await;

    ann.select_slot(0).await.unwrap();
    ann.others_in(Duration::from_secs(5)).await.unwrap();
    fetch(&instance, &mut ann).await;
    ann.attack(wolf).await.unwrap();
    let mut seen = wait(&mut ann, |got| got.contains(&Other::Damaged(wolf))).await;
    let off = |o: &Other| wears(std::slice::from_ref(o), wolf, None);
    seen.extend(no_others_for(&mut ann, 1_000, off).await);
    assert!(!wears(&seen, wolf, None), "{seen:#?}");

    // The second hit wears it out, and still costs no health.
    ann.others_in(Duration::from_secs(5)).await.unwrap();
    fetch(&instance, &mut ann).await;
    ann.attack(wolf).await.unwrap();
    seen.extend(wait(&mut ann, |got| wears(got, wolf, None)).await);
    assert!(healths(&seen, wolf).all(|h| h >= 10.0), "{seen:#?}");

    // Without it, the sword reaches the wolf.
    let seen = hit(&instance, &mut ann, wolf, |h| h < 10.0).await;
    assert!(!has(&seen, wolf, 10.0), "{seen:#?}");
    instance.shutdown().await;
}
