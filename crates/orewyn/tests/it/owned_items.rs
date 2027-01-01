//! Only the owner of an item picks it up, and stacks with different owners stay apart (issue
//! 3654).

use std::time::Duration;

use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn_shared::nbt::Tag;
use orewyn_shared::schematic::Entity;

use crate::common;
use crate::common::building::{item, joined, world};
use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::inventory::Player;
use crate::common::plugins;
use crate::common::scene;
use crate::common::worlds::entity_kind;
use crate::placed_entities::shown;
use crate::placed_with_data::{compound, entity, schematic, start, text};
use crate::schematic_entities::{left, paster, pasting};

/// A stack of three `name` at `pos` of the schematic that can be taken at once.
fn stack(name: &str, owner: Option<&str>, pos: [f64; 3]) -> Entity {
    let id = text(&format!("minecraft:{name}"));
    let item = Tag::Compound(compound([("id", id), ("count", Tag::Int(3))]));
    let mut dropped = compound([("Item", item)]);
    if let Some(owner) = owner {
        let uuid = offline_uuid(owner);
        let (parts, _) = uuid.as_bytes().as_chunks::<4>();
        let parts = parts.iter().map(|&p| i32::from_be_bytes(p)).collect();
        dropped.insert("Owner".to_owned(), Tag::IntArray(parts));
    }
    entity("minecraft:item", pos, dropped)
}

/// Reads for a second, then says how many of `name` the player has.
async fn has(player: &mut Player, name: &str) -> i32 {
    player.wait(1000).await;
    player.own.total(item(name))
}

async fn paste(client: &mut TestClient) {
    client.say("paste").await.unwrap();
}

/// A folder with the plugin that pastes `items`, and the one that says what is picked up.
fn pasting_and_seeing(items: Vec<Entity>) -> plugins::Dir {
    let both = plugins::packages_of(&["orewyn_test_templates", "orewyn_test_clients"]);
    let pasting = pasting(both, &schematic(items));
    common::clients::only_in(pasting, "test:items-see")
}

#[tokio::test]
async fn only_the_owner_takes_an_item_also_after_a_restart() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let saved = world("survival", 0.5, Some(&tmp.path().join("world")));
    let dir = pasting_and_seeing(vec![
        stack("emerald", Some("Ann"), [4.5, 0.0, 0.5]),
        stack("diamond", None, [8.5, 0.0, 0.5]),
    ]);
    let config = plugins::config(&dir, &saved);

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    paste(&mut ann).await;
    shown(&mut ann, 2).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    instance.command("tp Bob 14.5 63 1.5");
    assert_eq!(has(&mut bob, "emerald").await, 0);
    assert_eq!(bob.client.entities().count(), 2);
    instance.command("tp Bob 18.5 63 1.5");
    let mut told = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while told.is_empty() || bob.own.total(item("diamond")) != 3 {
        assert!(clock::now() < deadline, "{:#?}", common::logs::lines());
        told.extend(bob.wait(100).await);
    }
    told.extend(bob.wait(1000).await);
    // No plugin is asked about the item that is not his.
    assert_eq!(told, ["pickup minecraft:diamond 3"]);
    instance.command("tp Bob 0.5 63 0.5");

    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("tp Ann 14.5 63 1.5");
    ann.until(|p| p.own.total(item("emerald")) == 3).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn stacks_merge_only_with_the_same_owner_or_none() {
    common::logs::capture();
    let pair = |x: f64, one, two| [one, two].map(|owner| stack("emerald", owner, [x, 0.0, 0.5]));
    let items = [
        pair(2.5, Some("Ann"), Some("Bob")),
        pair(6.5, Some("Ann"), None),
        pair(10.5, Some("Ann"), Some("Ann")),
    ];
    let dir = paster(&schematic(items.concat()));
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    paste(&mut ann).await;
    // Only the two of Ann become one.
    assert_eq!(left(&mut ann, 5).await.len(), 5);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_and_a_mob_take_an_owned_item() {
    common::logs::capture();
    let dir = scene::add(paster(&schematic(vec![
        stack("emerald", Some("Ann"), [2.5, 1.0, 0.5]),
        stack("iron_sword", Some("Ann"), [6.5, 0.0, 0.5]),
        // Nothing takes this one: it shows that the paste came.
        stack("dirt", Some("Ann"), [10.5, 0.0, 0.5]),
    ])));
    let flat = common::setups::with_mobs(&world("creative", 0.5, None));
    let instance = start(&plugins::config(&dir, &flat)).await;
    let mut bob = joined(&instance, "Bob").await;
    scene::block(&instance, [12, 63, 1], "hopper");
    instance.command("summon zombie 16.5 63 1.5 {CanPickUpLoot:1b,equipment:{head:{id:\"minecraft:leather_helmet\"}}}");
    shown(&mut bob, 1).await;
    paste(&mut bob).await;
    // The emerald and the sword are gone: the zombie and the dirt stay.
    bob.others_in(Duration::from_secs(5)).await.unwrap();
    let mut stay = [entity_kind("item"), entity_kind("zombie")];
    stay.sort_unstable();
    assert_eq!(left(&mut bob, 2).await, stay);
    instance.shutdown().await;
}
