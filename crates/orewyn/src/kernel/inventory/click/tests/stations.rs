//! The same property on the screens of a stonecutter and a cartography table, whose outputs
//! turn one item into another.

use std::collections::BTreeSet;

use crate::kernel::claims::Charted;
use crate::model::item::{
    ClickMode, Cut, ItemKind, ItemStack, ItemTable, MapChange, Maps, NewMap, Recipes,
};
use proptest::prelude::*;

use super::super::{Board, Charting, Claimed, Drag, Grid, Make, Rule, Slot};
use super::{Screen, mode, stack, targets};

fn table() -> ItemTable {
    ItemTable::new([
        ItemKind::plain("minecraft:filled_map", 1, 64),
        ItemKind::plain("minecraft:map", 2, 64),
        ItemKind::plain("minecraft:paper", 3, 64),
        ItemKind::plain("minecraft:glass_pane", 4, 64),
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
            result: stack(&table(), 2, 1).unwrap(),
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
            anvil: None,
            claimed: Claimed::default(),
            trade: None,
            grid: Some(Grid {
                result: 6,
                first: 0,
                make,
            }),
            targets: &targets,
            creative: false,
            recipes,
            items,
            bundles: None,
            maps: None,
            unlocked: None,
            charted: Vec::new(),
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

fn clicks() -> impl Strategy<Value = Vec<(ClickMode, i16, i8)>> {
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
        charts(&mut screen, Charted::Copy);
        let before = owned(&screen);
        for (mode, slot, button) in clicks {
            screen.click(mode, slot, button);
            prop_assert_eq!(owned(&screen), before);
        }
    }
}

/// Maps whose ID is the damage of the stack; a marked one has the damage `MARKED`.
#[derive(Debug)]
struct FakeMaps;

const MARKED: u32 = u32::MAX;

impl Maps for FakeMaps {
    fn saved(&self, _: &ItemStack) -> bool {
        true
    }

    fn offer(&self, map: &ItemStack, _: MapChange) -> Option<ItemStack> {
        let mut out = map.with_count(1)?;
        out.damage = MARKED;
        Some(out)
    }

    fn take(&self, offered: &ItemStack, ahead: usize) -> Option<(ItemStack, NewMap)> {
        let id = i32::try_from(ahead).ok()? + 1;
        let mut out = offered.clone();
        out.damage = id.cast_unsigned();
        let change = MapChange::Lock;
        Some((
            out,
            NewMap {
                id,
                from: 0,
                change,
            },
        ))
    }

    fn save(&self, _: &[NewMap]) -> Result<(), String> {
        Ok(())
    }
}

/// A cartography table with maps, and paper or a pane (`extra`).
fn chart(extra: i32) -> Screen {
    let mut screen = station(Make::Chart, &[(0, 1, 20), (1, extra, 30), (8, extra, 7)]);
    let change = if extra == 3 {
        MapChange::Scale
    } else {
        MapChange::Lock
    };
    charts(&mut screen, Charted::Change(change));
    screen
}

/// A claimed table that answers `answer` for what its two inputs hold now.
fn charts(screen: &mut Screen, answer: Charted) {
    let inputs = [0, 1].map(|at| screen.board.slots[at].stack.clone());
    screen.board.claimed.charting = Some(Charting {
        inputs,
        answer: Some(answer),
    });
    screen.board.maps = Some(&FakeMaps);
}

/// The stacks that are not the output.
fn kept(screen: &Screen) -> impl Iterator<Item = &ItemStack> {
    let slots = screen.board.slots.iter().enumerate();
    slots
        .filter(|(i, _)| *i != 6)
        .filter_map(|(_, s)| s.stack.as_ref())
        .chain(&screen.board.cursor)
        .chain(&screen.board.thrown)
        .chain(&screen.board.spill)
}

/// No map is lost or made, each take costs one paper or pane and names its own new map, and
/// no marked stack leaves the output.
fn chart_property(
    mut screen: Screen,
    extra: i32,
    clicks: Vec<(ClickMode, i16, i8)>,
) -> Result<(), TestCaseError> {
    for (mode, slot, button) in clicks {
        screen.click(mode, slot, button);
        let count = |id| {
            let of = kept(&screen).filter(|s| s.kind.id == id);
            of.map(|s| u32::from(s.count)).sum::<u32>()
        };
        let takes = u32::try_from(screen.board.charted.len()).unwrap_or(u32::MAX);
        prop_assert_eq!(count(1), 20);
        prop_assert_eq!(count(extra) + takes, 37);
        prop_assert!(kept(&screen).all(|s| s.damage != MARKED));
        let new: u32 = kept(&screen)
            .filter(|s| s.damage != 0)
            .map(|s| u32::from(s.count))
            .sum();
        prop_assert!(new <= takes);
    }
    Ok(())
}

proptest! {
    #[test]
    fn scaling_never_makes_or_loses_items(clicks in clicks()) {
        chart_property(chart(3), 3, clicks)?;
    }

    #[test]
    fn locking_never_makes_or_loses_items(clicks in clicks()) {
        chart_property(chart(4), 4, clicks)?;
    }
}

#[test]
fn a_shift_click_gives_each_changed_map_its_own_id() {
    let mut screen = chart(3);
    screen.click(ClickMode::QuickMove, 6, 0);
    let ids: BTreeSet<i32> = screen.board.charted.iter().map(|m| m.id).collect();
    // The targets of this screen from slot 6 are slots 7 to 9, of which 8 holds paper.
    assert_eq!(ids.len(), 2);
    assert_eq!(screen.board.charted.len(), 2);
}

#[test]
fn creative_cannot_clone_a_marked_output() {
    let mut screen = chart(4);
    screen.board.creative = true;
    screen.click(ClickMode::Clone, 6, 0);
    assert_eq!(screen.board.cursor, None);
}
