//! Which slots each screen shows, in the order that the client numbers them, and where a shift
//! click moves a stack.

mod menu;
mod targets;

pub(crate) use menu::menu;
pub(crate) use targets::targets;
pub(in crate::inventory) use targets::worn_slot;

use super::Holding;
use crate::model::item::Equip;
use orewyn_shared::world::behaviour::Pos;

use super::click::{Grid, Make, Rule};
use super::container::Kind;
use super::enchanting::{ITEM, LAPIS};
use super::payment::PAYMENT;
use super::{OWN, WORN};

/// Where the stack of a slot is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotRef {
    Own(usize),
    Ender(usize),
    Block(Pos, usize),
    /// A slot of the minecart, boat or mount whose screen is open.
    Cart(usize),
    Table(usize),
    /// A slot of the plugin menu whose screen is open.
    Menu(usize),
}

/// The container screen that a player has open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Open {
    pub window: i32,
    pub world: String,
    /// The block that was used.
    pub used: Pos,
    pub kind: Kind,
    /// The blocks whose slots show, in order.
    pub at: Vec<Pos>,
    /// The minecart whose screen it is, which has no blocks.
    pub(crate) vehicle: Option<Holding>,
    /// A plugin opened it, so no block stands behind it.
    pub free: bool,
    /// A plugin runs the work of the station, so its slots take what the plugin may take.
    pub claimed: bool,
    /// The recipe that the player chose on a stonecutter, or the pattern on a loom.
    pub choice: Option<u16>,
}

/// The slots of a screen. The player's 36 come last, then, on a container screen, the off hand,
/// which no click can point at but the off hand key reaches.
pub(crate) struct Layout {
    pub slots: Vec<(SlotRef, Rule)>,
    /// How many of them the client numbers.
    pub visible: usize,
    pub hotbar: [usize; 9],
    pub off_hand: usize,
    pub grid: Option<Grid>,
}

/// What the second slot of a cartography table takes.
const CHART_EXTRAS: [&str; 3] = ["paper", "map", "glass_pane"];

const WEAR: [Equip; 4] = [Equip::Head, Equip::Chest, Equip::Legs, Equip::Feet];

/// The player's own window.
fn own() -> Layout {
    let slots = (0..OWN)
        .map(|i| {
            let rule = match i {
                0 => Rule::Result,
                5..9 => WEAR
                    .get(i - WORN.start)
                    .map_or(Rule::Any, |e| Rule::Wear(*e)),
                _ => Rule::Any,
            };
            (SlotRef::Own(i), rule)
        })
        .collect();
    Layout {
        slots,
        visible: OWN,
        hotbar: std::array::from_fn(|i| 36 + i),
        off_hand: 45,
        grid: Some(Grid {
            result: 0,
            first: 1,
            make: Make::Craft(2),
        }),
    }
}

/// The slots of a container, above the player's own.
fn upper(open: &Open) -> Vec<(SlotRef, Rule)> {
    match open.kind {
        Kind::Ender => (0..27).map(|i| (SlotRef::Ender(i), Rule::Any)).collect(),
        // Slot 0 of the table holds what a station makes, the others what it takes.
        Kind::Stonecutter => vec![
            (SlotRef::Table(1), Rule::Any),
            (SlotRef::Table(0), Rule::Result),
        ],
        Kind::Cartography => vec![
            (SlotRef::Table(1), Rule::Mapped),
            (SlotRef::Table(2), Rule::Only(&CHART_EXTRAS)),
            (SlotRef::Table(0), Rule::Result),
        ],
        Kind::Grindstone => vec![
            (SlotRef::Table(1), Rule::Grindable),
            (SlotRef::Table(2), Rule::Grindable),
            (SlotRef::Table(0), Rule::Result),
        ],
        Kind::Loom => vec![
            (SlotRef::Table(1), Rule::Loom(0)),
            (SlotRef::Table(2), Rule::Loom(1)),
            (SlotRef::Table(3), Rule::Loom(2)),
            (SlotRef::Table(0), Rule::Result),
        ],
        Kind::Enchanting => vec![
            (SlotRef::Table(ITEM), Rule::Single),
            (SlotRef::Table(LAPIS), Rule::Only(&["lapis_lazuli"])),
        ],
        Kind::Beacon => vec![(SlotRef::Table(PAYMENT), Rule::Payment)],
        Kind::Anvil | Kind::Merchant(_) => [1, 2, 0]
            .map(|i| {
                let rule = if i == 0 { Rule::Result } else { Rule::Any };
                (SlotRef::Table(i), rule)
            })
            .into(),
        Kind::Smithing => [1, 2, 3, 0]
            .map(|i| {
                let rule = if i == 0 { Rule::Result } else { Rule::Any };
                (SlotRef::Table(i), rule)
            })
            .into(),
        Kind::Crafting => (0..10)
            .map(|i| {
                let rule = if i == 0 { Rule::Result } else { Rule::Any };
                (SlotRef::Table(i), rule)
            })
            .collect(),
        // A locked slot is empty here and takes nothing, so no click moves what the plugin
        // shows in it.
        Kind::Menu { slots, open } => (0..usize::from(slots))
            .map(|i| {
                let rule = if open.contains(i) {
                    Rule::Any
                } else {
                    Rule::Output
                };
                (SlotRef::Menu(i), rule)
            })
            .collect(),
        // The rules of the two gear slots are its type's, which `assemble` fills in.
        Kind::Mount { columns } => (0..2 + 3 * usize::from(columns))
            .map(|i| (SlotRef::Cart(i), Rule::Any))
            .collect(),
        kind => container(open, kind),
    }
}

/// The slots of a block or a minecart that keeps items.
fn container(open: &Open, kind: Kind) -> Vec<(SlotRef, Rule)> {
    let size = kind.entity().map_or(0, |e| usize::from(e.1));
    let rule = move |i| match kind {
        Kind::Furnace(_) if i == 1 => Rule::Fuel,
        Kind::Furnace(_) if i == 2 => Rule::Output,
        Kind::Brewing => brewing(i, open.claimed),
        Kind::Shulker => Rule::NoShulker,
        _ => Rule::Any,
    };
    if open.vehicle.is_some() {
        return (0..size).map(|i| (SlotRef::Cart(i), rule(i))).collect();
    }
    open.at
        .iter()
        .flat_map(|at| (0..size).map(move |i| (SlotRef::Block(*at, i), rule(i))))
        .collect()
}

/// What slot `i` of a brewing stand takes; a claimed stand takes what its plugin may.
fn brewing(i: usize, claimed: bool) -> Rule {
    match i {
        0..3 if claimed => Rule::Single,
        0..3 => Rule::Bottle,
        3 if claimed => Rule::Any,
        3 => Rule::Reagent,
        _ => Rule::BrewFuel,
    }
}

fn grid(open: &Open) -> Option<Grid> {
    let (result, first, make) = match open.kind {
        Kind::Crafting => (0, 1, Make::Craft(3)),
        Kind::Stonecutter => (1, 0, Make::Cut(open.choice)),
        Kind::Cartography => (2, 0, Make::Chart),
        Kind::Smithing => (3, 0, Make::Smith),
        Kind::Grindstone => (2, 0, Make::Grind),
        Kind::Loom => (3, 0, Make::Weave),
        Kind::Anvil => (2, 0, Make::Anvil),
        Kind::Merchant(_) => (2, 0, Make::Trade),
        _ => return None,
    };
    Some(Grid {
        result,
        first,
        make,
    })
}

pub(crate) fn of(open: Option<&Open>) -> Layout {
    let Some(open) = open else {
        return own();
    };
    let mut slots = upper(open);
    slots.extend((9..45).map(|i| (SlotRef::Own(i), Rule::Any)));
    let visible = slots.len();
    slots.push((SlotRef::Own(45), Rule::Any));
    Layout {
        hotbar: std::array::from_fn(|i| visible - 9 + i),
        off_hand: visible,
        visible,
        slots,
        grid: grid(open),
    }
}
