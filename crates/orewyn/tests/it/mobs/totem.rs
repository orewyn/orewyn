//! A totem of undying saves a mob that holds one from a blow that would kill (issue #3149).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::gear::{slot_of, summoned};
use crate::common::building::{joined, start};
use crate::common::clock::InGame;
use crate::common::worlds::no_others_for;
use crate::mobs_hurt::{config, next, until};

const MAIN_HAND: u8 = 0;
const OFF_HAND: u8 = 1;
const DIES: i8 = 3;
/// Vanilla's entity event of the totem's animation and sound.
const TOTEM: i8 = 35;

/// One swing of Ann at the cow, where it is now, after her cooldown.
async fn swing(instance: &Instance, ann: &mut TestClient, cow: i32) -> Vec<Other> {
    let mut seen = ann.others_in(Duration::from_millis(900)).await.unwrap();
    instance.command("tp Ann @e[type=cow,limit=1]");
    seen.extend(ann.others_in(Duration::from_millis(200)).await.unwrap());
    ann.attack(cow).await.unwrap();
    seen
}

/// A cow with a totem in `hand` lives through the blows that would kill it, uses the totem
/// up and dies of later ones.
async fn saves(hand: &str, slot: u8) {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann netherite_sword");
    let data = format!("{{equipment:{{{hand}:{{id:\"minecraft:totem_of_undying\"}}}}}}");
    let (cow, _) = summoned(&instance, &mut ann, "cow", &data, slot).await;
    let saved = Other::Signalled(cow, TOTEM);
    let death = Other::Signalled(cow, DIES);
    // Ten health and eight damage for each swing: the second blow would kill.
    let mut seen = swing(&instance, &mut ann, cow).await;
    seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(cow))).await);
    seen.extend(swing(&instance, &mut ann, cow).await);
    seen.extend(
        next(&mut ann, |s| {
            s.contains(&saved) && s.iter().any(|o| matches!(o, Other::Equipped { .. }))
        })
        .await,
    );
    assert_eq!(slot_of(&seen, cow, slot), None, "{seen:#?}");
    seen.extend(no_others_for(&mut ann, 1_000, |o| *o == death).await);
    assert!(!seen.contains(&death), "{seen:#?}");

    // The totem is gone, so the cow dies now. Its absorption takes more than one blow.
    for _ in 0..3 {
        seen.extend(swing(&instance, &mut ann, cow).await);
    }
    until(&mut ann, &mut seen, |s| s.contains(&death)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_totem_in_the_main_hand_saves_a_mob() {
    saves("mainhand", MAIN_HAND).await;
}

#[tokio::test]
async fn a_totem_in_the_off_hand_saves_a_mob() {
    saves("offhand", OFF_HAND).await;
}
