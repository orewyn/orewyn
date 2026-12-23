//! Each click type gives the vanilla result.

use orewyn_model::item::ClickMode;

use super::Screen;

/// The cursor's place in [`Screen::held`].
const CURSOR: usize = 10;

type Held = &'static [(usize, i32, u8)];

struct Case {
    name: &'static str,
    slots: Held,
    cursor: Option<(i32, u8)>,
    clicks: &'static [(ClickMode, i16, i8)],
    want: Held,
}

use ClickMode::{Pickup, PickupAll, QuickCraft, QuickMove, Swap, Throw};

macro_rules! case {
    ($name:literal, $slots:expr, $cursor:expr, $clicks:expr, $want:expr) => {
        Case {
            name: $name,
            slots: &$slots,
            cursor: $cursor,
            clicks: &$clicks,
            want: &$want,
        }
    };
}
const CASES: &[Case] = &[
    case!(
        "left takes all",
        [(0, 1, 10)],
        None,
        [(Pickup, 0, 0)],
        [(CURSOR, 1, 10)]
    ),
    case!(
        "right takes the larger half",
        [(0, 1, 5)],
        None,
        [(Pickup, 0, 1)],
        [(0, 1, 2), (CURSOR, 1, 3)]
    ),
    case!(
        "left places all",
        [],
        Some((1, 10)),
        [(Pickup, 3, 0)],
        [(3, 1, 10)]
    ),
    case!(
        "right places one",
        [],
        Some((1, 10)),
        [(Pickup, 3, 1)],
        [(3, 1, 1), (CURSOR, 1, 9)]
    ),
    case!(
        "merge stops at the limit",
        [(0, 2, 10)],
        Some((2, 10)),
        [(Pickup, 0, 0)],
        [(0, 2, 16), (CURSOR, 2, 4)]
    ),
    case!(
        "other item swaps with the cursor",
        [(0, 1, 5)],
        Some((2, 3)),
        [(Pickup, 0, 0)],
        [(0, 2, 3), (CURSOR, 1, 5)]
    ),
    case!(
        "shift moves to the other side",
        [(0, 1, 40), (7, 1, 50)],
        None,
        [(QuickMove, 0, 0)],
        [(7, 1, 64), (8, 1, 26)]
    ),
    case!(
        "number key swaps",
        [(0, 1, 5), (8, 2, 3)],
        None,
        [(Swap, 0, 1)],
        [(0, 2, 3), (8, 1, 5)]
    ),
    case!(
        "off hand key swaps",
        [(0, 1, 5)],
        None,
        [(Swap, 0, 40)],
        [(9, 1, 5)]
    ),
    case!(
        "drop key throws one",
        [(0, 1, 5)],
        None,
        [(Throw, 0, 0)],
        [(0, 1, 4)]
    ),
    case!(
        "drop key with control throws the stack",
        [(0, 1, 5)],
        None,
        [(Throw, 0, 1)],
        []
    ),
    case!(
        "left drag shares evenly",
        [],
        Some((1, 10)),
        [
            (QuickCraft, -999, 0),
            (QuickCraft, 1, 1),
            (QuickCraft, 2, 1),
            (QuickCraft, 3, 1),
            (QuickCraft, -999, 2)
        ],
        [(1, 1, 3), (2, 1, 3), (3, 1, 3), (CURSOR, 1, 1)]
    ),
    case!(
        "right drag places one each",
        [],
        Some((1, 10)),
        [
            (QuickCraft, -999, 4),
            (QuickCraft, 1, 5),
            (QuickCraft, 2, 5),
            (QuickCraft, -999, 6)
        ],
        [(1, 1, 1), (2, 1, 1), (CURSOR, 1, 8)]
    ),
    case!(
        "double click gathers",
        [(0, 1, 5), (1, 1, 64), (2, 2, 4), (8, 1, 7)],
        Some((1, 1)),
        [(PickupAll, 4, 0)],
        [(1, 1, 13), (2, 2, 4), (CURSOR, 1, 64)]
    ),
];

#[test]
fn each_click_type_gives_the_vanilla_result() {
    for case in CASES {
        let mut screen = Screen::new(case.slots, case.cursor);
        for &(mode, slot, button) in case.clicks {
            screen.click(mode, slot, button);
        }
        assert_eq!(screen.held(), case.want, "{}", case.name);
    }
}
