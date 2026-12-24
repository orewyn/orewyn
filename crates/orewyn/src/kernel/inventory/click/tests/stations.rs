//! The same property on the screens of a stonecutter and a cartography table, whose outputs
//! turn one item into another.

use std::collections::BTreeSet;

use crate::model::item::{Cut, ItemKind, ItemTable, Recipes};
use proptest::prelude::*;

use super::super::{Board, Drag, Grid, Make, Rule, Slot};
use super::{Screen, mode, stack, targets};

fn table() -> ItemTable {
    ItemTable::new([
        ItemKind::plain("minecraft:filled_map", 1, 64),
        ItemKind::plain("minecraft:map", 2, 64),
    ])
}

/// A screen whose slot 6 is the output of `make`, over inputs from slot 0.
fn station(make: Make, contents: &[(usize, i32, u8)]) -> Screen {
    let items = Box::leak(Box::new(table()));
    let mut slots: Vec<Slot> = (0..10)
        .map(|i| Slot {
            stack: None,
            rule: if i == 6 { Rule::Result } else { Rule::Any },
        })
        .collect();
    for &(at, id, count) in contents {
        slots[at].stack = stack(items, id, count);
    }
    let recipes: &'static Recipes = Box::leak(Box::new(Recipes {
        cutting: [Cut {
            input: BTreeSet::from([1]),
            result: (2, 1),
        }]
        .into(),
        ..Recipes::default()
    }));
    Screen {
        board: Board {
            slots,
            cursor: None,
            hotbar: [7, 8, 9, 7, 8, 9, 7, 8, 9],
            off_hand: 9,
            grid: Some(Grid {
                result: 6,
                first: 0,
                make,
            }),
            targets: &targets,
            creative: false,
            recipes,
            items,
            spill: Vec::new(),
            thrown: Vec::new(),
            made: None,
            taken: None,
            crafted: 0,
            dragged: Vec::new(),
        },
        drag: Drag::default(),
    }
}

/// All items but what the output shows. Both stations make as many items as they take.
fn owned(screen: &Screen) -> u32 {
    let shown = screen.board.slots[6].stack.as_ref();
    let shown = shown.map_or(0, |s| u32::from(s.count));
    screen.total(1) + screen.total(2) - shown
}

fn clicks() -> impl Strategy<Value = Vec<(crate::model::item::ClickMode, i16, i8)>> {
    proptest::collection::vec(
        (mode(), prop_oneof![-2..11i16, Just(-999i16)], -1..11i8),
        0..80,
    )
}

proptest! {
    #[test]
    fn a_stonecutter_never_makes_or_loses_items(clicks in clicks()) {
        let mut screen = station(Make::Cut(Some(0)), &[(0, 1, 40), (8, 1, 9), (9, 2, 5)]);
        let before = owned(&screen);
        for (mode, slot, button) in clicks {
            screen.click(mode, slot, button);
            prop_assert_eq!(owned(&screen), before);
        }
    }

    #[test]
    fn a_cartography_table_never_makes_or_loses_items(clicks in clicks()) {
        // Copying turns a map and an empty map into two maps.
        let mut screen = station(Make::Chart, &[(0, 1, 20), (1, 2, 30), (8, 2, 7)]);
        let before = owned(&screen);
        for (mode, slot, button) in clicks {
            screen.click(mode, slot, button);
            prop_assert_eq!(owned(&screen), before);
        }
    }
}
