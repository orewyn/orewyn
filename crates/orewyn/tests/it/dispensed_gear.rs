//! What a dispenser puts on an animal and on the water, as a second player sees it (issue
//! #1330).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, ItemStack};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{item, joined, start, world};
use crate::common::worlds::entity_kind;
use crate::mobs_hurt::{config, next, spawned};

const BODY: u8 = 6;
const SADDLE: u8 = 7;
/// Where the metadata of a donkey says that it carries a chest.
const CARRIES: u8 = 19;

async fn got(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// Sets a dispenser that faces south and holds two of `item`, and fires it once.
async fn fire(instance: &Instance, client: &mut TestClient, x: i32, item: &str) -> Vec<Other> {
    instance.command(&format!(
        "setblock {x} 63 0 dispenser[facing=south]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:2}}]}}"
    ));
    instance.command(&format!("setblock {x} 63 -1 air"));
    got(client, 200).await;
    instance.command(&format!("setblock {x} 63 -1 redstone_block"));
    got(client, 800).await
}

/// Summons a mob in front of the dispenser at `x` and returns its entity ID.
async fn summon(
    instance: &Instance,
    client: &mut TestClient,
    x: i32,
    what: &str,
    data: &str,
) -> i32 {
    instance.command(&format!("summon {what} {x}.5 63 1.5 {data}"));
    let seen = got(client, 600).await;
    *spawned(&seen, what)
        .first()
        .unwrap_or_else(|| panic!("{what} at {x}: {seen:?}"))
}

/// The item that `seen` says `id` got in `slot`.
fn put_on(seen: &[Other], id: i32, slot: u8) -> Option<i32> {
    seen.iter()
        .filter_map(|o| match o {
            Other::Equipped { id: of, slots } if *of == id => slots.iter().find(|s| s.0 == slot),
            _ => None,
        })
        .find_map(|s| s.1)
}

fn thrown(seen: &[Other]) -> bool {
    !spawned(seen, "item").is_empty()
}

fn loaded(seen: &[Other], id: i32) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { id: of, values } if *of == id => values.iter().any(|(index, v)| {
            *index == CARRIES && matches!(v, EntityDataValue::Boolean { value: true })
        }),
        _ => false,
    })
}

#[tokio::test]
async fn a_dispenser_saddles_and_dresses_the_animals_that_take_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    // The mob, its data, what the dispenser holds and the slot it lands in. `None`: it is
    // thrown out.
    let cases = [
        ("horse", "{Tame:1b}", "saddle", Some(SADDLE)),
        ("horse", "{Tame:1b}", "iron_horse_armor", Some(BODY)),
        ("horse", "{}", "iron_horse_armor", None),
        ("llama", "{Tame:1b}", "red_carpet", Some(BODY)),
        ("donkey", "{Tame:1b}", "iron_horse_armor", None),
        ("pig", "{}", "saddle", Some(SADDLE)),
        ("strider", "{}", "saddle", Some(SADDLE)),
        ("happy_ghast", "{}", "white_harness", Some(BODY)),
        ("wolf", "{}", "wolf_armor", None),
        ("wolf", "{CanPickUpLoot:1b}", "wolf_armor", Some(BODY)),
        ("zombie", "{CanPickUpLoot:1b}", "iron_helmet", Some(5)),
    ];
    for (i, (what, data, gear, slot)) in cases.into_iter().enumerate() {
        let x = 2 + 2 * i32::try_from(i).unwrap();
        let id = summon(&instance, &mut bob, x, what, data).await;
        let seen = fire(&instance, &mut bob, x, gear).await;
        match slot {
            Some(slot) => {
                assert_eq!(
                    put_on(&seen, id, slot),
                    Some(item(gear)),
                    "{what} {gear}: {seen:?}"
                );
                assert!(!thrown(&seen), "{what} {gear}: {seen:?}");
            }
            None => assert!(thrown(&seen), "{what} {data} {gear}: {seen:?}"),
        }
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_donkey_keeps_its_chest_and_its_saddle() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let donkey = summon(&instance, &mut bob, 2, "donkey", "{Tame:1b}").await;

    let seen = fire(&instance, &mut bob, 2, "chest").await;
    assert!(loaded(&seen, donkey) && !thrown(&seen), "{seen:?}");
    // It has one now.
    let seen = fire(&instance, &mut bob, 2, "chest").await;
    assert!(thrown(&seen), "{seen:?}");
    let seen = fire(&instance, &mut bob, 2, "saddle").await;
    assert_eq!(
        put_on(&seen, donkey, SADDLE),
        Some(item("saddle")),
        "{seen:?}"
    );

    // A client that comes back later sees both.
    let mut cat = joined(&instance, "Cat").await;
    instance.command("tp Cat 400.5 63 0.5");
    got(&mut cat, 1_000).await;
    instance.command("tp Cat 0.5 63 0.5");
    let seen = next(&mut cat, |s| {
        let id = spawned(s, "donkey").first().copied();
        id.is_some_and(|id| loaded(s, id) && put_on(s, id, SADDLE).is_some())
    })
    .await;
    let again = spawned(&seen, "donkey")[0];
    assert_eq!(
        put_on(&seen, again, SADDLE),
        Some(item("saddle")),
        "{seen:?}"
    );

    instance.shutdown().await;
}

#[tokio::test]
async fn a_pig_that_dies_drops_the_saddle_that_a_dispenser_put_on_it() {
    let instance = start(&config(None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    // A pig walks, so it is walled in where it is summoned.
    for wall in ["1 63 1", "3 63 1", "2 63 2"] {
        instance.command(&format!("setblock {wall} stone"));
    }
    let pig = summon(&instance, &mut bob, 2, "pig", "").await;
    let seen = fire(&instance, &mut bob, 2, "saddle").await;
    assert_eq!(put_on(&seen, pig, SADDLE), Some(item("saddle")), "{seen:?}");

    instance.command("give Bob netherite_sword");
    got(&mut bob, 500).await;
    let mut seen = Vec::new();
    for _ in 0..4 {
        instance.command("tp Bob @e[type=pig,limit=1]");
        got(&mut bob, 300).await;
        bob.attack(pig).await.unwrap();
        seen.extend(got(&mut bob, 900).await);
    }
    let drops = spawned(&seen, "item");
    let saddle = seen.iter().any(|o| match o {
        Other::Described { id, values } if drops.contains(id) => values.iter().any(|(_, v)| {
            matches!(v, EntityDataValue::ItemStack { value: ItemStack::Stack { item: i, .. } }
                if i.0 == item("saddle"))
        }),
        _ => false,
    });
    assert!(saddle, "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_puts_a_boat_on_water_and_else_throws_it_out() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    // The item, what the floor in front becomes, and the block in front.
    let cases = [
        ("oak_boat", "water", "air", Some(63.0)),
        ("bamboo_chest_raft", "water", "water", Some(64.0)),
        ("oak_boat", "stone", "air", None),
    ];
    for (i, (boat, floor, front, height)) in cases.into_iter().enumerate() {
        let x = 2 + 4 * i32::try_from(i).unwrap();
        instance.command(&format!("setblock {x} 62 1 {floor}"));
        instance.command(&format!("setblock {x} 63 1 {front}"));
        let seen = fire(&instance, &mut bob, x, boat).await;
        let at = seen.iter().find_map(|o| match o {
            Other::Spawned { kind, position, .. } => Some((*kind, *position)),
            _ => None,
        });
        let (kind, at) = at.unwrap_or_else(|| panic!("{boat} {front}: {seen:?}"));
        let Some(height) = height else {
            assert_eq!(kind, entity_kind("item"), "{boat} {front}");
            continue;
        };
        assert_eq!(kind, entity_kind(boat), "{boat} {front}");
        // Out of the middle of the dispenser by 0.5625 and half the width of a boat.
        assert!((at.2 - 1.75).abs() < 0.01, "{boat} {front}: {at:?}");
        // The water may have moved it by the time it is seen.
        assert!((at.1 - height).abs() < 0.6, "{boat} {front}: {at:?}");
    }
    instance.shutdown().await;
}
