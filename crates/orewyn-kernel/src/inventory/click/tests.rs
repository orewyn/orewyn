//! The property that no sequence of clicks makes or loses an item, and the screen of the tests.

use crate::model::item::ClickMode::{Pickup, PickupAll, QuickCraft, QuickMove, Swap, Throw};
use crate::model::item::{ClickMode, ItemKind, ItemStack, ItemTable, Recipes, SlotClick};
use proptest::prelude::*;

use super::{Board, Claimed, Drag, Rule, Slot};

fn table() -> ItemTable {
    ItemTable::new([
        ItemKind::plain("minecraft:stone", 1, 64),
        ItemKind::plain("minecraft:egg", 2, 16),
    ])
}

fn stack(items: &ItemTable, id: i32, count: u8) -> Option<ItemStack> {
    items.by_id(id).and_then(|k| ItemStack::new(k, count))
}

/// Ten slots: 0 to 6 the container, 7 to 9 the "hotbar" and off hand. A shift click moves to
/// the other side.
fn targets(from: usize, _: &ItemStack) -> Vec<usize> {
    if from < 7 {
        (7..10).collect()
    } else {
        (0..7).collect()
    }
}

mod anvil;
mod stations;
mod table;

struct Screen {
    board: Board<'static>,
    drag: Drag,
}

impl Screen {
    fn new(contents: &[(usize, i32, u8)], cursor: Option<(i32, u8)>) -> Self {
        let items = Box::leak(Box::new(table()));
        Self::with(items, Box::leak(Box::default()), contents, cursor)
    }

    fn with(
        items: &'static ItemTable,
        recipes: &'static Recipes,
        contents: &[(usize, i32, u8)],
        cursor: Option<(i32, u8)>,
    ) -> Self {
        let mut slots: Vec<Slot> = (0..10)
            .map(|_| Slot {
                stack: None,
                rule: Rule::Any,
            })
            .collect();
        for &(at, id, count) in contents {
            slots[at].stack = stack(items, id, count);
        }
        Self {
            board: Board {
                slots,
                cursor: cursor.and_then(|(id, n)| stack(items, id, n)),
                hotbar: [7, 8, 9, 7, 8, 9, 7, 8, 9],
                off_hand: 9,
                grid: None,
                anvil: None,
                claimed: Claimed::default(),
                trade: None,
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

    fn click(&mut self, mode: ClickMode, slot: i16, button: i8) {
        let click = SlotClick {
            window: 0,
            slot,
            button,
            mode,
            block: None,
        };
        self.board.click(click, &mut self.drag);
    }

    /// The slots that hold something, and the cursor last, as `(slot, item, count)`.
    fn held(&self) -> Vec<(usize, i32, u8)> {
        let slots = self.board.slots.iter().map(|s| s.stack.as_ref());
        slots
            .chain([self.board.cursor.as_ref()])
            .enumerate()
            .filter_map(|(i, s)| s.map(|s| (i, s.kind.id, s.count)))
            .collect()
    }

    fn total(&self, id: i32) -> u32 {
        let held = self.held().into_iter();
        let out = self.board.spill.iter().chain(&self.board.thrown);
        let spilled = out.map(|s| (0, s.kind.id, s.count));
        held.chain(spilled)
            .filter(|h| h.1 == id)
            .map(|h| u32::from(h.2))
            .sum()
    }
}

#[test]
fn a_number_key_cannot_put_an_item_into_an_output() {
    let mut screen = Screen::new(&[(7, 1, 5)], None);
    screen.board.slots[0].rule = Rule::Output;
    screen.click(Swap, 0, 0);
    screen.click(Pickup, 0, 0);
    assert_eq!(screen.held(), [(7, 1, 5)]);
}

#[test]
fn the_drop_key_takes_one_from_an_output() {
    let mut screen = Screen::new(&[(0, 1, 5)], None);
    screen.board.slots[0].rule = Rule::Output;
    screen.click(Throw, 0, 0);
    assert_eq!(screen.held(), [(0, 1, 4)]);
    assert_eq!(screen.total(1), 5);
}

fn mode() -> impl Strategy<Value = ClickMode> {
    prop_oneof![
        Just(Pickup),
        Just(QuickMove),
        Just(Swap),
        Just(ClickMode::Clone),
        Just(Throw),
        Just(QuickCraft),
        Just(PickupAll),
    ]
}

fn clicks() -> impl Strategy<Value = Vec<(ClickMode, i16, i8)>> {
    proptest::collection::vec(
        (mode(), prop_oneof![-2..11i16, Just(-999i16)], -1..11i8),
        0..80,
    )
}

proptest! {
    /// Survival clicks, valid or not, never make and never lose an item, no stack goes over
    /// its limit, and an empty output, such as a locked slot of a plugin menu, stays empty.
    #[test]
    fn clicks_never_make_or_lose_items(clicks in clicks()) {
        let mut screen = Screen::new(&[(0, 1, 64), (1, 1, 7), (2, 2, 16), (8, 2, 3)], Some((1, 30)));
        screen.board.slots[3].rule = Rule::Output;
        screen.board.slots[4].rule = Rule::NoShulker;
        let before = (screen.total(1), screen.total(2));
        for (mode, slot, button) in clicks {
            screen.click(mode, slot, button);
            prop_assert_eq!((screen.total(1), screen.total(2)), before);
            let over = screen.board.slots.iter().filter_map(|s| s.stack.as_ref())
                .chain(&screen.board.cursor)
                .any(|s| s.count == 0 || s.count > s.kind.max_stack);
            prop_assert!(!over);
            prop_assert_eq!(&screen.board.slots[3].stack, &None);
        }
    }
}
