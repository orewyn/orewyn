//! Which slots each screen shows, in the order that the client numbers them, and where a shift
//! click moves a stack.

use crate::model::Text;
use crate::model::item::{Equip, ItemStack, Recipes};
use orewyn_shared::world::behaviour::Pos;

use super::click::{CHART_MAPS, Grid, Make, Rule, is_one_of};
use super::container::Kind;
use super::{OFF_HAND, OWN, WORN};

/// Where the stack of a slot is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SlotRef {
    Own(usize),
    Ender(usize),
    Block(Pos, usize),
    Table(usize),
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
    /// The recipe that the player chose on a stonecutter.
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
            (SlotRef::Table(1), Rule::Only(&CHART_MAPS)),
            (SlotRef::Table(2), Rule::Only(&CHART_EXTRAS)),
            (SlotRef::Table(0), Rule::Result),
        ],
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
        kind => {
            let size = kind.entity().map_or(0, |e| usize::from(e.1));
            let rule = move |i| match kind {
                Kind::Furnace(_) if i == 1 => Rule::Fuel,
                Kind::Furnace(_) if i == 2 => Rule::Output,
                Kind::Shulker => Rule::NoShulker,
                _ => Rule::Any,
            };
            open.at
                .iter()
                .flat_map(|at| (0..size).map(move |i| (SlotRef::Block(*at, i), rule(i))))
                .collect()
        }
    }
}

fn grid(open: &Open) -> Option<Grid> {
    let (result, first, make) = match open.kind {
        Kind::Crafting => (0, 1, Make::Craft(3)),
        Kind::Stonecutter => (1, 0, Make::Cut(open.choice)),
        Kind::Cartography => (2, 0, Make::Chart),
        Kind::Smithing => (3, 0, Make::Smith),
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

/// Where a shift click moves a stack from slot `from`, in order of preference.
pub(crate) fn targets(
    open: Option<&Open>,
    visible: usize,
    recipes: &Recipes,
    from: usize,
    stack: &ItemStack,
) -> Vec<usize> {
    let Some(open) = open else {
        return own_targets(from, stack);
    };
    let upper = visible - 36;
    let (main, hot) = (upper..visible - 9, visible - 9..visible);
    if from < upper {
        // Out of the grid into the main part first; out of anything else from the far end.
        // What a station takes goes back as the crafting grid does.
        let input = match open.kind {
            Kind::Crafting => from > 0,
            Kind::Stonecutter | Kind::Cartography | Kind::Smithing => from + 1 < upper,
            _ => false,
        };
        return if input {
            (upper..visible).collect()
        } else {
            (upper..visible).rev().collect()
        };
    }
    let other: Vec<usize> = if main.contains(&from) {
        hot.collect()
    } else {
        main.collect()
    };
    match open.kind {
        Kind::Furnace(kind) if recipes.cooking.contains_key(&(kind, stack.kind.id)) => vec![0],
        Kind::Furnace(_) if stack.kind.fuel > 0 => vec![1],
        Kind::Crafting => (1..10).chain(other).collect(),
        Kind::Stonecutter if recipes.cuts(stack.kind.id).next().is_some() => vec![0],
        Kind::Cartography if is_one_of(stack, &CHART_MAPS) => vec![0],
        Kind::Cartography if is_one_of(stack, &CHART_EXTRAS) => vec![1],
        Kind::Smithing => {
            let place = (0..3).find(|at| recipes.smiths(*at, stack.kind.id));
            place.map_or(other, |at| vec![at])
        }
        Kind::Furnace(_) | Kind::Stonecutter | Kind::Cartography => other,
        _ => (0..upper).collect(),
    }
}

/// The slot of the player's window in which an item is worn.
pub(super) fn worn_slot(at: Equip) -> Option<usize> {
    match at {
        Equip::OffHand => Some(OFF_HAND),
        _ => WEAR.iter().position(|e| *e == at).map(|i| WORN.start + i),
    }
}

fn own_targets(from: usize, stack: &ItemStack) -> Vec<usize> {
    let worn = stack.kind.equip.and_then(worn_slot);
    let rest: Vec<usize> = match from {
        0 => (9..45).rev().collect(),
        9..36 => (36..45).collect(),
        36..45 => (9..36).collect(),
        _ => (9..45).collect(),
    };
    let worn = worn.filter(|_| (9..45).contains(&from));
    worn.into_iter().chain(rest).collect()
}

/// The screen's ID in the menu registry and its title.
///
/// `ponytail:` the titles are English text and not the client's translation. Upgrade path: a
/// translated text in the model.
pub(crate) fn menu(open: &Open) -> (i32, Text) {
    use crate::model::item::CookingKind;
    let (id, title) = match open.kind {
        Kind::Rows(_) if open.at.len() == 2 => (5, "Large Chest"),
        Kind::Rows("minecraft:barrel") => (2, "Barrel"),
        Kind::Rows(_) => (2, "Chest"),
        Kind::Ender => (2, "Ender Chest"),
        Kind::Shulker => (21, "Shulker Box"),
        Kind::Hopper => (17, "Item Hopper"),
        Kind::Grid("minecraft:dropper") => (6, "Dropper"),
        Kind::Grid(_) => (6, "Dispenser"),
        Kind::Furnace(CookingKind::Smelting) => (15, "Furnace"),
        Kind::Furnace(CookingKind::Blasting) => (11, "Blast Furnace"),
        Kind::Furnace(CookingKind::Smoking) => (23, "Smoker"),
        Kind::Crafting => (13, "Crafting"),
        Kind::Stonecutter => (25, "Stonecutter"),
        Kind::Cartography => (24, "Cartography Table"),
        Kind::Smithing => (22, "Upgrade Gear"),
        // No screen opens for a campfire.
        Kind::Campfire | Kind::Furnace(CookingKind::Campfire) => (2, "Campfire"),
    };
    (id, Text::plain(title))
}
