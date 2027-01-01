//! A change that a plugin makes to the data of an entity reaches the players who see it.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::VarInt;

use crate::common::building::{joined, providers};
use crate::common::plugins;
use crate::common::worlds::others_until;
use crate::mobs_hurt::{next, spawned};

/// The metadata of a custom name and of no gravity.
const NAME: u8 = 2;
const NO_GRAVITY: u8 = 5;
/// The metadata of the size of a slime and of the left horn of a goat.
const SIZE: u8 = 18;
const LEFT_HORN: u8 = 19;

/// The last value `index` of `mob` that `ann` is told after sending `command`, once it is one
/// that `due` accepts.
async fn told(
    ann: &mut TestClient,
    command: &str,
    (mob, index): (i32, u8),
    due: impl Fn(&EntityDataValue) -> bool,
) -> Option<EntityDataValue> {
    ann.command(command).await.unwrap();
    let last = |seen: &[Other]| {
        let values = seen.iter().filter_map(|o| match o {
            Other::Described { id, values } if *id == mob => Some(values),
            _ => None,
        });
        let values = values.flatten().filter(|(i, _)| *i == index);
        values.map(|(_, value)| value.clone()).next_back()
    };
    let seen = others_until(ann, |seen| last(seen).is_some_and(|v| due(&v))).await;
    last(&seen)
}

#[tokio::test]
async fn a_player_who_sees_an_entity_sees_its_data_change() {
    let dir = scene::add(plugins::package_of("orewyn_test_nbt_data"));
    let ops = dir.path.join("ops.json");
    let ann = offline_uuid("Ann");
    let list = format!(r#"[{{"uuid":"{ann}","name":"Ann","level":4}}]"#);
    std::fs::write(&ops, list).unwrap();
    let ops = ops.display().to_string();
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
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];

    let named = "nbt-merge @e[type=cow] {CustomName:'Bea',NoGravity:1b}";
    let set =
        |v: &EntityDataValue| matches!(v, EntityDataValue::OptionalComponent { value: Some(_) });
    let name = told(&mut ann, named, (cow, NAME), set).await;
    assert!(
        matches!(
            name,
            Some(EntityDataValue::OptionalComponent { value: Some(_) })
        ),
        "{name:?}"
    );

    let fall = "nbt-merge @e[type=cow] {NoGravity:0b}";
    let falls = EntityDataValue::Boolean { value: false };
    let gravity = told(&mut ann, fall, (cow, NO_GRAVITY), |v| *v == falls).await;
    assert_eq!(gravity, Some(falls));

    let unname = "nbt-remove @e[type=cow] CustomName";
    let none = EntityDataValue::OptionalComponent { value: None };
    let name = told(&mut ann, unname, (cow, NAME), |v| *v == none).await;
    assert_eq!(name, Some(none));

    // A value whose default depends on the type: a slime of size 1, a goat with horns.
    scene::summon(&instance, "slime", [5.5, 63.0, 0.5], "{NoAI:1b,Size:3}");
    scene::summon(
        &instance,
        "goat",
        [7.5, 63.0, 0.5],
        "{NoAI:1b,HasLeftHorn:0b}",
    );
    let seen = next(&mut ann, |s| !spawned(s, "goat").is_empty()).await;
    let slime = spawned(&seen, "slime")[0];
    let goat = spawned(&seen, "goat")[0];
    let one = EntityDataValue::Int { value: VarInt(1) };
    let shrink = "nbt-remove @e[type=slime] Size";
    let size = told(&mut ann, shrink, (slime, SIZE), |v| *v == one).await;
    assert_eq!(size, Some(one));
    let grown = EntityDataValue::Boolean { value: true };
    let regrow = "nbt-remove @e[type=goat] HasLeftHorn";
    let horn = told(&mut ann, regrow, (goat, LEFT_HORN), |v| *v == grown).await;
    assert_eq!(horn, Some(grown));
    instance.shutdown().await;
}
