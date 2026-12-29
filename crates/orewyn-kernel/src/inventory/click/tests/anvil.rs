//! What taking the result of an anvil uses up.

use crate::model::item::ClickMode::{Pickup, Swap, Throw};
use crate::model::item::{Forged, ItemStack};

use super::super::{Anvil, Grid, Make, Rule};
use super::Screen;

/// Takes the result in slot 2 of an anvil whose inputs are one stone and five eggs, at
/// `level` with a cost of 3. Returns what is held and the levels paid.
fn take(materials: u8, only_rename: bool, level: u32) -> (Vec<(usize, i32, u8)>, u32) {
    // The screen of the tests borrows nothing that is shorter lived.
    let forge = Box::leak(Box::new(move |input: &ItemStack, _: Option<&ItemStack>| {
        Forged {
            result: Some(input.clone()),
            cost: 3,
            materials,
            only_rename,
        }
    }));
    let mut screen = Screen::new(&[(0, 1, 1), (1, 2, 5)], None);
    screen.board.slots[2].rule = Rule::Result;
    screen.board.grid = Some(Grid {
        result: 2,
        first: 0,
        make: Make::Anvil,
    });
    screen.board.anvil = Some(Anvil::new(forge, level));
    screen.click(Swap, 2, 1);
    screen.click(Pickup, 2, 0);
    let paid = screen.board.anvil.as_ref().map_or(0, |a| a.paid);
    // The result slot shows what the inputs would make; it is nobody's item.
    let mut held = screen.held();
    held.retain(|h| h.0 != 2);
    (held, paid)
}

#[test]
fn a_repair_uses_up_as_much_material_as_it_needs() {
    // The swap puts the stone into the second hotbar slot, 8.
    assert_eq!(take(2, false, 3), (vec![(1, 2, 3), (8, 1, 1)], 3));
}

#[test]
fn a_rename_leaves_the_second_input() {
    assert_eq!(take(0, true, 9), (vec![(1, 2, 5), (8, 1, 1)], 3));
}

#[test]
fn another_use_takes_the_whole_second_input() {
    assert_eq!(take(0, false, 3), (vec![(8, 1, 1)], 3));
}

#[test]
fn nothing_moves_without_the_levels() {
    assert_eq!(take(0, false, 2), (vec![(0, 1, 1), (1, 2, 5)], 0));
}

#[test]
fn the_drop_key_pays_for_the_result_and_throws_it() {
    let mut screen = Screen::new(&[(0, 1, 1), (1, 2, 5)], None);
    let forge = Box::leak(Box::new(|input: &ItemStack, _: Option<&ItemStack>| {
        Forged {
            result: Some(input.clone()),
            cost: 3,
            materials: 2,
            only_rename: false,
        }
    }));
    screen.board.slots[2].rule = Rule::Result;
    screen.board.grid = Some(Grid {
        result: 2,
        first: 0,
        make: Make::Anvil,
    });
    screen.board.anvil = Some(Anvil::new(forge, 3));
    screen.click(Throw, 2, 0);
    let thrown: Vec<_> = screen
        .board
        .thrown
        .iter()
        .map(|s| (s.kind.id, s.count))
        .collect();
    assert_eq!(thrown, [(1, 1)]);
    assert_eq!(screen.held(), [(1, 2, 3)]);
    assert_eq!(screen.board.anvil.as_ref().map(|a| a.paid), Some(3));
}
