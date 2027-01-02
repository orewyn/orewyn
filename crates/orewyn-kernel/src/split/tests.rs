use std::collections::{BTreeMap, BTreeSet};

use super::{Numbers, Part, Split};
use crate::kernel::melee::Melee;
use crate::kernel::store::EntityId;

mod entities;
mod steps;
mod worlds;

/// A player in world `a`, one in `b`, and one in no world.
const IN_A: EntityId = EntityId(1);
const IN_B: EntityId = EntityId(2);
const NOWHERE: EntityId = EntityId(3);

fn members() -> BTreeMap<EntityId, String> {
    BTreeMap::from([(IN_A, "a".to_owned()), (IN_B, "b".to_owned())])
}

fn part(world: &str, index: u64) -> Part {
    Part::new(BTreeSet::from([world.to_owned()]), &members(), index, 2)
}

/// Splits `value` by both worlds in the order given, checks what left and what stayed, puts
/// it together in that order and returns how it looks then.
fn round_trip<T: Split + std::fmt::Debug>(mut value: T, order: [&str; 2]) -> String {
    let [first, second] = order;
    let one = value.split(&part(first, 0));
    let two = value.split(&part(second, 1));
    value.join(one);
    value.join(two);
    format!("{value:?}")
}

#[test]
fn a_part_takes_the_rows_of_its_players_and_leaves_those_of_no_world() {
    let mut map = BTreeMap::from([(IN_A, 'a'), (IN_B, 'b'), (NOWHERE, 'n')]);
    let mut set = BTreeSet::from([(IN_A, 0), (IN_B, 0), (NOWHERE, 0)]);
    let mut list = vec![(NOWHERE, 'n'), (IN_B, 'b'), (IN_A, 'x'), (IN_A, 'y')];
    let mut worlds = BTreeMap::from([("a".to_owned(), 1), ("b".to_owned(), 2)]);
    let a = part("a", 0);
    assert_eq!(map.split(&a), BTreeMap::from([(IN_A, 'a')]));
    assert_eq!(set.split(&a), BTreeSet::from([(IN_A, 0)]));
    assert_eq!(list.split(&a), [(IN_A, 'x'), (IN_A, 'y')]);
    assert_eq!(worlds.split(&a), BTreeMap::from([("a".to_owned(), 1)]));
    assert_eq!(map.into_keys().collect::<Vec<_>>(), [IN_B, NOWHERE]);
    assert_eq!(set.len(), 2);
    assert_eq!(list, [(NOWHERE, 'n'), (IN_B, 'b')]);
}

#[test]
fn lists_are_put_together_in_the_order_of_the_joins() {
    let list = vec![(NOWHERE, 'n'), (IN_B, 'b'), (IN_A, 'a')];
    let want = format!("{:?}", [(NOWHERE, 'n'), (IN_A, 'a'), (IN_B, 'b')]);
    assert_eq!(round_trip(list, ["a", "b"]), want);
}

fn melee() -> Melee {
    let mut melee = Melee::default();
    for player in [IN_A, IN_B, NOWHERE] {
        melee.fighters.entry(player).or_default();
    }
    melee.numbered.take();
    melee
}

#[test]
fn splitting_and_putting_together_gives_back_an_equal_value() {
    let before = format!("{:?}", melee());
    assert_eq!(round_trip(melee(), ["a", "b"]), before);
    // By B before A, the rows that are keyed come out the same.
    let map = || BTreeMap::from([(IN_A, 'a'), (IN_B, 'b'), (NOWHERE, 'n')]);
    assert_eq!(round_trip(map(), ["a", "b"]), round_trip(map(), ["b", "a"]));
}

#[test]
fn the_parts_of_a_split_never_give_the_same_number() {
    let mut whole = Numbers::default();
    let mut seen = BTreeSet::from([whole.take()]);
    for _ in 0..3 {
        let mut one = whole.split(&part("a", 0));
        let mut two = whole.split(&part("b", 1));
        for _ in 0..3 {
            assert!(seen.insert(one.take()));
        }
        assert!(seen.insert(two.take()));
        whole.join(one);
        whole.join(two);
        assert!(seen.insert(whole.take()));
    }
}

#[test]
fn a_part_that_takes_no_number_changes_none() {
    let mut whole = Numbers::default();
    let none = whole.split(&part("a", 1));
    whole.join(none);
    assert_eq!(whole, Numbers::default());
    assert_eq!(whole.take(), 1);
}
