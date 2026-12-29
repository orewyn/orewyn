//! A change that a plugin makes to the data of an entity reaches the players who see it.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::VarInt;

use crate::common::building::{joined, providers};
use crate::common::plugins;
use crate::mobs_hurt::{next, spawned};

/// The metadata of a custom name and of no gravity.
const NAME: u8 = 2;
const NO_GRAVITY: u8 = 5;
/// The metadata of the size of a slime and of the left horn of a goat.
const SIZE: u8 = 18;
const LEFT_HORN: u8 = 19;

/// The last value `index` of `mob` that `ann` is told after sending `command`.
async fn told(
    ann: &mut TestClient,
    command: &str,
    (mob, index): (i32, u8),
) -> Option<EntityDataValue> {
    ann.command(command).await.unwrap();
    let seen = ann.others_for(Duration::from_secs(1)).await.unwrap();
    let values = seen.into_iter().filter_map(|o| match o {
        Other::Described { id, values } if id == mob => Some(values),
        _ => None,
    });
    let values = values.flatten().filter(|(i, _)| *i == index);
    values.map(|(_, value)| value).next_back()
}

#[tokio::test]
async fn a_player_who_sees_an_entity_sees_its_data_change() {
    let dir = plugins::package_of("orewyn_test_nbt_data");
    let ops = dir.path.join("ops.json").display().to_string();
    let extra = format!(
        "ops-file = {ops:?}\ngamemode = \"creative\"\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n"
    );
    let config = plugins::config(&dir, &extra);
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("op Ann");
    instance.command("summon cow 3.5 63 0.5 {NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];

    let named = "nbt-merge @e[type=cow] {CustomName:'Bea',NoGravity:1b}";
    let name = told(&mut ann, named, (cow, NAME)).await;
    assert!(
        matches!(
            name,
            Some(EntityDataValue::OptionalComponent { value: Some(_) })
        ),
        "{name:?}"
    );

    let fall = "nbt-merge @e[type=cow] {NoGravity:0b}";
    let gravity = told(&mut ann, fall, (cow, NO_GRAVITY)).await;
    assert_eq!(gravity, Some(EntityDataValue::Boolean { value: false }));

    let unname = "nbt-remove @e[type=cow] CustomName";
    let name = told(&mut ann, unname, (cow, NAME)).await;
    assert_eq!(
        name,
        Some(EntityDataValue::OptionalComponent { value: None })
    );

    // A value whose default depends on the type: a slime of size 1, a goat with horns.
    instance.command("summon slime 5.5 63 0.5 {NoAI:1b,Size:3}");
    instance.command("summon goat 7.5 63 0.5 {NoAI:1b,HasLeftHorn:0b}");
    let seen = next(&mut ann, |s| !spawned(s, "goat").is_empty()).await;
    let slime = spawned(&seen, "slime")[0];
    let goat = spawned(&seen, "goat")[0];
    let size = told(&mut ann, "nbt-remove @e[type=slime] Size", (slime, SIZE)).await;
    assert_eq!(size, Some(EntityDataValue::Int { value: VarInt(1) }));
    let horn = told(
        &mut ann,
        "nbt-remove @e[type=goat] HasLeftHorn",
        (goat, LEFT_HORN),
    )
    .await;
    assert_eq!(horn, Some(EntityDataValue::Boolean { value: true }));
    instance.shutdown().await;
}
