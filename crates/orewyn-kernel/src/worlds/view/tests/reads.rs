//! What a call reads and compares with stays as its view shows it.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::worlds;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::{Op, Reading, Sender};
use crate::model::item::{InventoryOp, ItemKind, ItemStack};
use crate::model::{FolderChange, PluginFolder};

fn folder(word: &str) -> PluginFolder {
    PluginFolder {
        values: BTreeMap::from([("word".to_owned(), word.to_owned())]),
        ..PluginFolder::default()
    }
}

#[test]
fn a_view_keeps_the_folders_of_its_publication() {
    let worlds = worlds();
    worlds.add_plugin_folders(BTreeMap::from([("a:b".to_owned(), folder("old"))]));
    worlds.publish_view();
    let held = worlds.latest_view();
    worlds.change_plugin_folder(&FolderChange {
        plugin: "a:b".to_owned(),
        files: BTreeMap::new(),
        values: Some(folder("new").values),
    });
    assert_eq!(held.plugin_values("a:b")["word"], "old");
    assert_eq!(worlds.latest_view().plugin_values("a:b")["word"], "old");
    worlds.publish_view();
    assert_eq!(worlds.latest_view().plugin_values("a:b")["word"], "new");
}

#[test]
fn a_plugin_that_is_not_on_yet_gets_a_view_with_its_folder() {
    let worlds = worlds();
    worlds.publish_view();
    let born = worlds.view_with_folders(BTreeMap::from([("a:b".to_owned(), folder("hello"))]));
    assert_eq!(born.plugin_values("a:b")["word"], "hello");
    assert!(worlds.plugin_values("a:b").is_empty(), "not committed yet");
    assert!(worlds.latest_view().plugin_values("a:b").is_empty());
}

#[test]
fn a_call_that_was_given_a_view_keeps_it_when_it_asks_for_the_newest() {
    let worlds = worlds();
    worlds.publish_view();
    let reading = Reading::default();
    reading.give(worlds.view_with_folders(BTreeMap::from([("a:b".to_owned(), folder("hello"))])));
    reading.latest(&worlds, "a:b");
    assert_eq!(
        reading.of(&worlds, "a:b").plugin_values("a:b")["word"],
        "hello"
    );
    reading.end();
    assert!(reading.of(&worlds, "a:b").plugin_values("a:b").is_empty());
}

#[test]
fn a_view_keeps_the_instance_facts_and_the_same_facts_publish_nothing() {
    let worlds = worlds();
    worlds.set_instance_facts(|facts| facts.max_players = 7);
    worlds.publish_view();
    let held = worlds.latest_view();
    worlds.set_instance_facts(|facts| facts.max_players = 7);
    worlds.publish_view();
    assert!(Arc::ptr_eq(&held, &worlds.latest_view()));
    worlds.set_instance_facts(|facts| facts.max_players = 8);
    worlds.publish_view();
    assert_eq!(held.instance_facts().max_players, 7);
    assert_eq!(worlds.latest_view().instance_facts().max_players, 8);
}

/// A stack of the item `name`.
fn stack(name: &str) -> ItemStack {
    let kind = format!(r#"{{"name":"{name}","id":1,"max_stack":64,"max_damage":0,"fuel":0}}"#);
    let kind: ItemKind = serde_json::from_str(&kind).unwrap();
    ItemStack::new(&Arc::new(kind), 1).unwrap()
}

#[test]
fn a_slot_is_compared_with_what_the_view_of_the_call_shows() {
    let worlds = worlds();
    let player = EntityId(1);
    worlds.place(player, "w");
    let handle = worlds.handles().ensure(player);
    let (shown, held) = (stack("t:shown"), stack("t:held"));
    let carry = |stack: &ItemStack| {
        worlds.publish_carried_of(player, 0, std::iter::once((0, stack)));
    };
    carry(&shown);
    worlds.publish_view();
    let view = worlds.latest_view();
    // The tick changes the slot while the call runs.
    carry(&held);
    let by = Sender {
        plugin: "a:b",
        call: 1,
    };
    let slots = vec![(0, None)];
    worlds.set_slots(&view, &by, handle, slots).unwrap();
    let ops = worlds.take();
    let [
        (
            _,
            Op::Inventory {
                op: InventoryOp::Set(writes),
                ..
            },
        ),
    ] = &*ops
    else {
        panic!("one change of the inventory, not {ops:?}");
    };
    assert_eq!(writes[0].seen.as_ref(), Some(&shown));
}

#[test]
fn the_slots_of_a_menu_are_a_read_of_the_view() {
    use orewyn_contracts::host_contracts::read_only;
    assert!(read_only("host:menus/write", "slot-items"));
    assert!(!read_only("host:menus/write", "open"));
}
