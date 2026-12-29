//! A mannequin of a world or of `summon` shows what its data says, and is hurt as vanilla's.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::Either;
use orewyn::protocol::generated::types::{EntityDataValue, HumanoidArm, Pose};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, start, world};
use crate::common::clock::InGame;
use crate::common::worlds::join;
use crate::mobs_hurt::{next, spawned};

/// The metadata indices of a mannequin of vanilla 26.4.1.
const POSE: u8 = 6;
const HEALTH: u8 = 9;
const MAIN_HAND: u8 = 15;
const LAYERS: u8 = 16;
const PROFILE: u8 = 17;
const IMMOVABLE: u8 = 18;
const DESCRIPTION: u8 = 19;

/// Summons a mannequin beside Ann and returns its ID with what she is told of it.
async fn summon(instance: &Instance, ann: &mut TestClient, data: &str) -> (i32, Vec<Other>) {
    instance.command(&format!("summon mannequin 1.5 63 0.5 {data}"));
    appeared(ann).await
}

async fn appeared(ann: &mut TestClient) -> (i32, Vec<Other>) {
    let mut seen = next(ann, |s| !spawned(s, "mannequin").is_empty()).await;
    seen.extend(ann.others_in(Duration::from_millis(500)).await.unwrap());
    (spawned(&seen, "mannequin")[0], seen)
}

/// The last value that `seen` tells of the entity `of` at `index`.
fn value(seen: &[Other], of: i32, index: u8) -> Option<EntityDataValue> {
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { id, values } if *id == of => Some(values),
        _ => None,
    });
    let mut at = values.flatten().filter(|(i, _)| *i == index);
    at.next_back().map(|(_, v)| v.clone())
}

fn health(seen: &[Other], of: i32) -> Option<f32> {
    match value(seen, of, HEALTH) {
        Some(EntityDataValue::Float { value }) => Some(value),
        _ => None,
    }
}

const DRESSED: &str = "{CustomName:\"Bob\",CustomNameVisible:1b,pose:\"crouching\",\
    main_hand:\"left\",hidden_layers:[\"cape\",\"hat\"],immovable:1b,description:\"Shopkeeper\",\
    profile:{name:\"Notch\",id:[I;1,2,3,4],\
    properties:[{name:\"textures\",value:\"abc\",signature:\"sig\"}]}}";

fn shows_all(seen: &[Other], id: i32) {
    let at = |index| value(seen, id, index).unwrap_or_else(|| panic!("{index}: {seen:#?}"));
    assert!(matches!(
        at(POSE),
        EntityDataValue::Pose {
            value: Pose::Crouching
        }
    ));
    let hand = at(MAIN_HAND);
    assert!(
        matches!(
            hand,
            EntityDataValue::HumanoidArm {
                value: HumanoidArm::Left
            }
        ),
        "{hand:?}"
    );
    assert!(matches!(
        at(LAYERS),
        EntityDataValue::Byte { value: 0b011_1110 }
    ));
    assert!(matches!(
        at(IMMOVABLE),
        EntityDataValue::Boolean { value: true }
    ));
    for (index, text) in [(2, "Bob"), (DESCRIPTION, "Shopkeeper")] {
        let shown = format!("{:?}", at(index));
        assert!(shown.contains(text), "{shown}");
    }
    let EntityDataValue::ResolvableProfile { value } = at(PROFILE) else {
        panic!("{seen:#?}");
    };
    let Either::Left(profile) = value.profile else {
        panic!("{value:?}");
    };
    assert_eq!(profile.name.as_str(), "Notch");
    let textures = &profile.properties[0];
    assert_eq!(textures.value.as_str(), "abc");
    assert!(textures.signature.is_some());
}

#[tokio::test]
async fn a_loaded_mannequin_shows_each_of_its_values() {
    let dir = tempfile::tempdir().unwrap();
    let saved = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&saved, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let (id, seen) = summon(&instance, &mut ann, DRESSED).await;
    shows_all(&seen, id);
    instance.shutdown().await;

    let instance = start(&saved, "stone").await;
    // She reads what comes with the chunks too, which `joined` would pass over.
    let (mut ann, _) = join(&instance, "Ann").await;
    let (id, seen) = appeared(&mut ann).await;
    shows_all(&seen, id);
    instance.shutdown().await;
}

#[tokio::test]
async fn one_without_data_has_every_layer_and_may_hide_its_description() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let (id, seen) = summon(&instance, &mut ann, "").await;
    let layers = value(&seen, id, LAYERS);
    assert!(
        matches!(layers, Some(EntityDataValue::Byte { value: 0x7f })),
        "{seen:#?}"
    );
    instance.command("kill @e[type=mannequin]");
    ann.others_in(Duration::from_millis(1_500)).await.unwrap();
    let (id, seen) = summon(&instance, &mut ann, "{hide_description:1b}").await;
    let line = value(&seen, id, DESCRIPTION);
    assert!(
        matches!(
            line,
            Some(EntityDataValue::OptionalComponent { value: None })
        ),
        "{line:?}"
    );
    instance.shutdown().await;
}

/// Swings at it after the cooldown of a sword, and returns what follows.
async fn hit(ann: &mut TestClient, id: i32) -> Vec<Other> {
    ann.others_in(Duration::from_millis(900)).await.unwrap();
    ann.attack(id).await.unwrap();
    ann.others_in(Duration::from_millis(600)).await.unwrap()
}

fn moved(seen: &[Other], of: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Moved { id, .. } if *id == of))
}

#[tokio::test]
async fn a_sword_hurts_it_pushes_it_and_kills_it_with_nothing_left() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    let (id, _) = summon(&instance, &mut ann, "").await;
    let seen = hit(&mut ann, id).await;
    assert_eq!(health(&seen, id), Some(14.0), "{seen:#?}");
    assert!(moved(&seen, id), "{seen:#?}");
    let mut all = Vec::new();
    for _ in 0..3 {
        instance.command("tp @e[type=mannequin] 1.5 63 0.5");
        all.extend(hit(&mut ann, id).await);
    }
    all.extend(ann.others_in(Duration::from_millis(1_500)).await.unwrap());
    let gone = all
        .iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)));
    assert!(gone, "{all:#?}");
    for kind in ["item", "experience_orb"] {
        assert!(spawned(&all, kind).is_empty(), "{all:#?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn an_immovable_one_is_hurt_and_stays_where_it_is() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    let (id, _) = summon(&instance, &mut ann, "{immovable:1b}").await;
    let seen = hit(&mut ann, id).await;
    assert_eq!(health(&seen, id), Some(14.0), "{seen:#?}");
    assert!(!moved(&seen, id), "{seen:#?}");
    instance.shutdown().await;
}
