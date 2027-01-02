//! The tables that are keyed by world.

use std::collections::{BTreeMap, BTreeSet};

use super::{IN_A, IN_B, NOWHERE, part, round_trip};
use crate::kernel::inventory::{Inventories, Inventory};
use crate::kernel::split::{Saves, Split, give_back, lend};
use crate::model::item::ContainerData;

fn key(world: &str) -> (String, u8) {
    (world.to_owned(), 0)
}

#[test]
fn a_part_takes_the_rows_of_its_worlds() {
    let mut map = BTreeMap::from([(key("a"), 'a'), (key("b"), 'b')]);
    let mut set = BTreeSet::from([key("a"), key("b")]);
    let a = part("a", 0);
    assert_eq!(map.split(&a), BTreeMap::from([(key("a"), 'a')]));
    assert_eq!(set.split(&a), BTreeSet::from([key("a")]));
    assert_eq!(map.into_keys().collect::<Vec<_>>(), [key("b")]);
    assert_eq!(set, BTreeSet::from([key("b")]));
}

fn inventories() -> Inventories {
    let mut all = Inventories::default();
    for player in [IN_A, IN_B, NOWHERE] {
        all.players.insert(player, Inventory::default());
    }
    for world in ["a", "b"] {
        let campfire = (world.to_owned(), [1, 2, 3]);
        all.campfires.insert(campfire, ContainerData::default());
    }
    all
}

#[test]
fn the_inventories_come_back_equal_in_either_order() {
    let before = format!("{:?}", inventories());
    assert_eq!(round_trip(inventories(), ["a", "b"]), before);
    assert_eq!(round_trip(inventories(), ["b", "a"]), before);
    let mut whole = inventories();
    let a = whole.split(&part("a", 0));
    assert_eq!(a.players.keys().copied().collect::<Vec<_>>(), [IN_A]);
    assert_eq!(a.campfires.len(), 1);
    assert!(whole.players.contains_key(&NOWHERE));
}

#[test]
fn worlds_of_one_save_are_each_lent_its_row() {
    let slots = BTreeMap::from([("a".to_owned(), "save"), ("b".to_owned(), "save")]);
    let mut rows = BTreeMap::from([("save".to_owned(), 1), ("other".to_owned(), 2)]);
    let [a, b] = ["a", "b"].map(|w| Saves::of(&part(w, 0), &slots, |id| id));
    assert_eq!(a, b);
    let lent = lend(&rows, &a);
    assert_eq!(lent, BTreeMap::from([("save".to_owned(), 1)]));
    assert_eq!(lend(&rows, &b), lent);
    // A part may read a row first. The whole then keeps it.
    give_back(&mut rows, lent);
    give_back(&mut rows, BTreeMap::from([("new".to_owned(), 3)]));
    assert_eq!(rows.len(), 3);
    assert_eq!(rows.get("save"), Some(&1));
}
