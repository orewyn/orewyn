//! An item with `PickupDelay` 32767 is never picked up and merges with nothing (issue 3663).

use orewyn::wire::Nbt;
use orewyn_shared::nbt::Tag;
use orewyn_shared::schematic::Entity;

use crate::common;
use crate::common::building::{item, joined, world};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::placed_with_data::{compound, entity, schematic, start, text};
use crate::saved_entities::stored;
use crate::schematic_entities::{left, paster};

fn stack(name: &str, delay: Option<i16>) -> Entity {
    let id = text(&format!("minecraft:{name}"));
    let item = Tag::Compound(compound([("id", id), ("count", Tag::Int(3))]));
    let mut dropped = compound([("Item", item)]);
    if let Some(delay) = delay {
        dropped.insert("PickupDelay".to_owned(), Tag::Short(delay));
    }
    entity("minecraft:item", [4.5, 0.0, 0.5], &dropped)
}

#[tokio::test]
async fn an_item_that_is_never_picked_up_stays_so_and_merges_with_nothing() {
    common::logs::capture();
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("world");
    let saved = world("survival", 0.5, Some(&path));
    // All lie in one place, so all are looked at in the same ticks.
    let dir = scene::add(paster(&schematic(vec![
        stack("emerald", Some(i16::MAX)),
        stack("emerald", Some(i16::MAX)),
        stack("diamond", None),
    ])));
    let instance = start(&common::plugins::config(&dir, &saved)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.say("paste").await.unwrap();
    left(&mut ann.client, 3).await;
    scene::teleport(&instance, "Ann", [14.5, 63.0, 1.5]);
    ann.until(|p| p.own.total(item("diamond")) == 3).await;
    // Longer than the 40 ticks after which resting items merge.
    ann.stays(3000, |p| p.own.total(item("emerald")) == 0).await;
    left(&mut ann.client, 2).await;
    instance.shutdown().await;

    let delays: Vec<_> = stored(&path)
        .iter()
        .filter(|e| e.id.as_deref() == Some("minecraft:item"))
        .map(|e| e.encode().get("PickupDelay").cloned())
        .collect();
    assert_eq!(
        delays,
        [Some(Nbt::Short(i16::MAX)), Some(Nbt::Short(i16::MAX))]
    );
}
