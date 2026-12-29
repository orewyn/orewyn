//! Breeding the vanilla animals: a client feeds two of a kind and sees their baby.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::Other;

use crate::common;
use crate::mobs_hurt::{spawned, until};
use common::building::{joined, start, with_mobs, world};

mod cubs;

/// The entity event of the hearts, and the index of the baby flag.
const HEARTS: i8 = 18;
const BABY: u8 = 16;

fn hearts(seen: &[Other], of: i32) -> usize {
    let wanted = Other::Signalled(of, HEARTS);
    seen.iter().filter(|&o| *o == wanted).count()
}

fn is_baby(seen: &[Other], of: i32) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { id, values } => {
            *id == of && values.contains(&(BABY, EntityDataValue::Boolean { value: true }))
        }
        _ => false,
    })
}

#[tokio::test]
async fn two_cows_that_are_fed_have_a_calf() {
    hurry();
    have_a_baby("cow", "wheat").await;
}

#[tokio::test]
async fn two_goats_that_are_fed_have_a_kid() {
    hurry();
    have_a_baby("goat", "wheat").await;
}

#[tokio::test]
async fn two_bees_that_are_fed_have_a_baby() {
    hurry();
    have_a_baby("bee", "poppy").await;
}

#[tokio::test]
async fn two_armadillos_that_are_fed_have_a_baby() {
    hurry();
    have_a_baby("armadillo", "spider_eye").await;
}

#[tokio::test]
async fn two_rabbits_that_are_fed_have_a_kit() {
    hurry();
    have_a_baby("rabbit", "carrot").await;
}

/// The index of the flag of a goat that screams.
const SCREAMING: u8 = 18;

#[tokio::test]
async fn two_screaming_goats_have_a_screaming_kid() {
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann wheat 8");
    instance.command("summon goat 2.5 63 1.5 {IsScreamingGoat:1b}");
    instance.command("summon goat 2.5 63 -0.5 {IsScreamingGoat:1b}");
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| spawned(s, "goat").len() == 2).await;

    for parent in spawned(&seen, "goat") {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    until(&mut ann, &mut seen, |s| spawned(s, "goat").len() == 3).await;
    let kid = spawned(&seen, "goat")[2];
    let screams = (SCREAMING, EntityDataValue::Boolean { value: true });
    until(&mut ann, &mut seen, |s| {
        is_baby(s, kid)
            && s.iter().any(|o| {
                matches!(o, Other::Described { id, values }
                    if *id == kid && values.contains(&screams))
            })
    })
    .await;
    instance.shutdown().await;
}

pub(crate) async fn have_a_baby(animal: &str, food: &str) {
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(&format!("give Ann {food} 8"));
    instance.command(&format!("summon {animal} 2.5 63 1.5"));
    instance.command(&format!("summon {animal} 2.5 63 -0.5"));
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| spawned(s, animal).len() == 2).await;
    let parents = spawned(&seen, animal);

    for &parent in &parents {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    until(&mut ann, &mut seen, |s| spawned(s, animal).len() == 3).await;
    let calf = spawned(&seen, animal)[2];
    until(&mut ann, &mut seen, |s| {
        is_baby(s, calf) && !spawned(s, "experience_orb").is_empty()
    })
    .await;

    // Hearts when fed, and hearts again with the calf.
    for &parent in &parents {
        assert_eq!(hearts(&seen, parent), 2, "{seen:#?}");
    }
    // A parent rests: it takes no more food.
    ann.use_entity(parents[0], InteractionHand::MainHand)
        .await
        .unwrap();
    seen.extend(ann.others_in(Duration::from_secs(2)).await.unwrap());
    assert_eq!(hearts(&seen, parents[0]), 2);
    instance.shutdown().await;
}

#[tokio::test]
async fn two_chickens_that_are_fed_have_a_chick() {
    hurry();
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann wheat_seeds 8");
    instance.command("summon chicken 2.5 63 1.5");
    instance.command("summon chicken 2.5 63 -0.5");
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| spawned(s, "chicken").len() == 2).await;

    for parent in spawned(&seen, "chicken") {
        ann.use_entity(parent, InteractionHand::MainHand)
            .await
            .unwrap();
    }
    until(&mut ann, &mut seen, |s| spawned(s, "chicken").len() == 3).await;
    let chick = spawned(&seen, "chicken")[2];
    until(&mut ann, &mut seen, |s| is_baby(s, chick)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_summoned_with_a_negative_age_is_a_calf() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon cow 2.5 63 1.5 {Age:-24000}");
    let mut seen = Vec::new();
    until(&mut ann, &mut seen, |s| {
        spawned(s, "cow")
            .first()
            .is_some_and(|&calf| is_baby(s, calf))
    })
    .await;
    instance.shutdown().await;
}
