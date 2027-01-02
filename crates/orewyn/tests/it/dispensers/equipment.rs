//! What a dispenser puts on a player or an armour stand, as a second player sees it.

use crate::common;

use crate::common::scene::start;
use common::building::{handled, item, joined, passes, world};
use common::mobs::spawned;
use common::worlds::{others_until, until, watch};
use orewyn::tools::testclient::{Other, Seen, TestClient};

const MAIN_HAND: u8 = 0;
const CHEST: u8 = 4;
const HEAD: u8 = 5;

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
    passes(&mut bob, [3, 63, 0], "dispenser[facing=west]").await;
    // Ann stands there by the time the instance answers this.
    handled(&mut ann).await;

    instance.command("setblock 4 63 0 redstone_block");
    let seen = watch(&instance, &mut bob, |got| !put_on(got, HEAD).is_empty()).await;
    assert_eq!(put_on(&seen, HEAD), [item("iron_helmet")], "{seen:?}");
    assert_eq!(spawned(&seen, "item"), 0, "{seen:?}");
    // The player hears it, from among the sounds of players.
    let equip = |s: &Seen| {
        matches!(s, Seen::PlayedSound { name, category, .. }
            if name == "minecraft:item.armor.equip_iron" && category == "Player")
    };
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let heard = until(&mut ann, read, |got| got.iter().any(equip)).await;
    assert!(heard.iter().any(equip), "{heard:?}");

    // The slot is taken now, so the second one is thrown out, at the feet of the player, who
    // picks it up into the empty hand.
    instance.command("setblock 4 63 0 air");
    passes(
        &mut bob,
        [3, 63, 0],
        "dispenser[facing=west,triggered=false]",
    )
    .await;
    instance.command("setblock 4 63 0 redstone_block");
    let seen = watch(&instance, &mut bob, |got| {
        !put_on(got, MAIN_HAND).is_empty()
    })
    .await;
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
    others_until(&mut bob, |got| spawned(got, "armor_stand") > 0).await;

    instance.command("setblock 7 63 0 redstone_block");
    let seen = watch(&instance, &mut bob, |got| !put_on(got, CHEST).is_empty()).await;
    assert_eq!(put_on(&seen, CHEST), [item("iron_chestplate")], "{seen:?}");
    assert_eq!(spawned(&seen, "item"), 0, "{seen:?}");

    instance.command("setblock 3 63 0 redstone_block");
    let seen = watch(&instance, &mut bob, |got| spawned(got, "item") > 0).await;
    assert_eq!(spawned(&seen, "item"), 1, "{seen:?}");
    instance.shutdown().await;
}
