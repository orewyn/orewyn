//! What a dispenser puts on a player or an armour stand, as a second player sees it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{item, joined, start, world};
use common::worlds::entity_kind;
use orewyn::tools::testclient::{Other, Seen, TestClient};

const MAIN_HAND: u8 = 0;
const CHEST: u8 = 4;
const HEAD: u8 = 5;

async fn got(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// The items that `of` says were put into an equipment slot.
fn put_on(of: &[Other], slot: u8) -> Vec<i32> {
    of.iter()
        .filter_map(|o| match o {
            Other::Equipped { slots, .. } => slots.iter().find(|(s, _)| *s == slot),
            _ => None,
        })
        .filter_map(|(_, item)| *item)
        .collect()
}

/// How many items lie thrown out.
fn thrown(of: &[Other]) -> usize {
    let wanted = entity_kind("item");
    of.iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == wanted))
        .count()
}

fn dispenser(at: &str, facing: &str, item: &str) -> String {
    format!(
        "setblock {at} dispenser[facing={facing}]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1}}]}}"
    )
}

#[tokio::test]
async fn a_dispenser_dresses_the_player_in_front_once() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(2.5, 63.0, 0.5).await.unwrap();
    // Helmets do not stack, so each has a slot.
    let helmet = "id:\"minecraft:iron_helmet\",count:1";
    instance.command(&format!(
        "setblock 3 63 0 dispenser[facing=west]{{Items:[{{Slot:0b,{helmet}}},{{Slot:1b,{helmet}}}]}}"
    ));
    got(&mut bob, 500).await;

    instance.command("setblock 4 63 0 redstone_block");
    let seen = got(&mut bob, 1_000).await;
    assert_eq!(put_on(&seen, HEAD), [item("iron_helmet")], "{seen:?}");
    assert_eq!(thrown(&seen), 0, "{seen:?}");
    // The player hears it, from among the sounds of players.
    let heard = common::worlds::seen(&mut ann, 500).await;
    let equip = |s: &Seen| {
        matches!(s, Seen::PlayedSound { name, category, .. }
            if name == "minecraft:item.armor.equip_iron" && category == "Player")
    };
    assert!(heard.iter().any(equip), "{heard:?}");

    // The slot is taken now, so the second one is thrown out, at the feet of the player, who
    // picks it up into the empty hand.
    instance.command("setblock 4 63 0 air");
    got(&mut bob, 500).await;
    instance.command("setblock 4 63 0 redstone_block");
    let seen = got(&mut bob, 1_000).await;
    assert_eq!(put_on(&seen, HEAD), Vec::<i32>::new(), "{seen:?}");
    assert_eq!(put_on(&seen, MAIN_HAND), [item("iron_helmet")], "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_dresses_an_armour_stand_but_not_its_hand() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command(&dispenser("5 64 0", "down", "armor_stand"));
    instance.command("setblock 5 65 0 redstone_block");
    instance.command(&dispenser("6 63 0", "west", "iron_chestplate"));
    // A shield goes into a hand, which a stand without arms keeps shut.
    instance.command(&dispenser("4 63 0", "east", "shield"));
    got(&mut bob, 1_000).await;

    instance.command("setblock 7 63 0 redstone_block");
    let seen = got(&mut bob, 1_000).await;
    assert_eq!(put_on(&seen, CHEST), [item("iron_chestplate")], "{seen:?}");
    assert_eq!(thrown(&seen), 0, "{seen:?}");

    instance.command("setblock 3 63 0 redstone_block");
    let seen = got(&mut bob, 1_000).await;
    assert_eq!(thrown(&seen), 1, "{seen:?}");
    instance.shutdown().await;
}
