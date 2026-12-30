//! The armour of a plugin's wolf (`test:herd`): its owner puts it on, repairs it and takes it
//! off with shears, and it takes the hits for the wolf until it is worn out.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use super::healing::{fetch, has, healths, hit, wait};
use crate::advancements::Told;
use crate::common::building::item;
use crate::common::clock::InGame;
use crate::common::inventory::Player;
use crate::common::mobs::{dropped, herd_world};
use crate::common::plugins;
use crate::common::worlds::{join, no_others_for};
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
    instance.command("clear Ann");
    instance.command("give Ann diamond_sword");
    // 4 of its 64 points are left, less than one hit of the sword takes.
    instance.command("give Ann wolf_armor[damage=60]");
    instance.command("give Ann armadillo_scute");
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

/// The damage of the first `name` that the player holds.
fn damage(player: &Player, name: &str) -> Option<i32> {
    let mut slots = player.own.slots.iter();
    slots.find(|s| s.1.item == item(name)).map(|s| s.1.damage)
}

#[tokio::test]
async fn shears_of_the_owner_take_the_armor_off_a_wolf_and_wear() {
    let (instance, mut ann) = herd_world().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    instance.command("clear Ann");
    instance.command("give Ann wolf_armor[damage=10]");
    instance.command("give Ann shears");
    let armor = Some(item("wolf_armor"));
    offer(&instance, &mut ann, wolf, 0).await;
    wait(&mut ann, |got| wears(got, wolf, armor)).await;

    // Shears of another player leave it on: hers would not wear below if his had taken it.
    let (mut bob, _) = join(&instance, "Bob").await;
    instance.command("give Bob shears");
    instance.command("tp Bob 0.5 63 0.5");
    offer(&instance, &mut bob, wolf, 0).await;

    offer(&instance, &mut ann, wolf, 1).await;
    wait(&mut ann, |got| wears(got, wolf, None)).await;

    // She picks up what dropped.
    let mut ann = Player::new(ann);
    instance.command("tp Bob 20.5 63 0.5");
    instance.command("tp Ann 1.5 63 0.5");
    ann.until(|p| damage(p, "wolf_armor") == Some(10) && damage(p, "shears") == Some(1))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn shears_leave_armor_that_has_the_curse_of_binding() {
    let (instance, mut ann) = herd_world().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    instance.command("clear Ann");
    instance.command("give Ann wolf_armor[enchantments={binding_curse:1}]");
    instance.command("give Ann shears");
    let armor = Some(item("wolf_armor"));
    offer(&instance, &mut ann, wolf, 0).await;
    wait(&mut ann, |got| wears(got, wolf, armor)).await;

    offer(&instance, &mut ann, wolf, 1).await;
    // Shears that take nothing leave the click to the wolf, which stands up. Waiting for
    // that keeps the next command behind the click.
    let stands = |o: &Other| matches!(o, Other::Described { id, .. } if *id == wolf);
    wait(&mut ann, |got| got.iter().any(stands)).await;

    // Creative mode takes it off.
    instance.command("gamemode creative Ann");
    offer(&instance, &mut ann, wolf, 1).await;
    wait(&mut ann, |got| wears(got, wolf, None)).await;
    // The try in survival mode did not wear the shears, so it took nothing.
    let mut ann = Player::new(ann);
    instance.command("give Ann stick");
    ann.until(|p| damage(p, "stick").is_some() && damage(p, "shears") == Some(0))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn shearing_the_armor_off_a_wolf_earns_its_advancement() {
    let (instance, mut ann) = herd_world().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    instance.command("clear Ann");
    instance.command("give Ann wolf_armor");
    instance.command("give Ann shears");
    offer(&instance, &mut ann, wolf, 0).await;
    wait(&mut ann, |got| wears(got, wolf, Some(item("wolf_armor")))).await;

    offer(&instance, &mut ann, wolf, 1).await;
    Told::default()
        .hear(&mut ann, "husbandry/remove_wolf_armor", "remove_wolf_armor")
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_what_shears_take_off_a_wolf() {
    let packages = [
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_entity_acts",
    ];
    // Only the one that changes drops listens.
    let others = ["stop", "see", "slack", "keep", "guard"];
    let dir = others
        .iter()
        .fold(plugins::packages_of(&packages), |d, one| {
            d.toggle(&format!("test:entity-acts-{one}"), false)
        });
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    instance.command("clear Ann");
    instance.command("give Ann wolf_armor");
    instance.command("give Ann shears");
    offer(&instance, &mut ann, wolf, 0).await;
    wait(&mut ann, |got| wears(got, wolf, Some(item("wolf_armor")))).await;

    offer(&instance, &mut ann, wolf, 1).await;
    let diamond = |got: &[Other]| dropped(got).contains(&item("diamond"));
    wait(&mut ann, diamond).await;
    instance.shutdown().await;
}
