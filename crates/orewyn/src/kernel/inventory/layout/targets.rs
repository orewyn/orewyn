//! Where a shift click moves a stack.

use crate::model::item::{Equip, ItemStack, Recipes};

use super::super::click::is_one_of;
use super::super::container::Kind;
use super::super::payment::PAYMENT_ITEMS;
use super::super::{OFF_HAND, WORN};
use super::{CHART_EXTRAS, Open, WEAR};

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
            Kind::Stonecutter
            | Kind::Cartography
            | Kind::Smithing
            | Kind::Grindstone
            | Kind::Loom
            | Kind::Anvil
            | Kind::Merchant(_) => from + 1 < upper,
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
        // What a plugin cooks or brews is not listed: fuel to its slot, the rest to the
        // inputs, an item that does not stack to the bottles first.
        Kind::Furnace(_) if open.claimed && stack.kind.fuel == 0 => vec![0],
        Kind::Brewing if open.claimed && stack.kind.brewing_uses > 0 => vec![4, 3],
        Kind::Brewing if open.claimed && stack.kind.max_stack == 1 => vec![0, 1, 2, 3],
        Kind::Brewing if open.claimed => vec![3, 0, 1, 2],
        Kind::Furnace(kind) if recipes.cooking.contains_key(&(kind, stack.kind.id)) => vec![0],
        Kind::Furnace(_) if stack.kind.fuel > 0 => vec![1],
        // Fuel first, then the ingredient; else the bottle slots.
        // ponytail: vanilla tries the ingredient slot only when the fuel slot takes none,
        // so what is left after a partly filled fuel slot goes there too early.
        Kind::Brewing if stack.kind.brewing_uses > 0 => {
            let reagent = recipes.brewing.takes_reagent(stack.kind.id);
            std::iter::once(4).chain(reagent.then_some(3)).collect()
        }
        Kind::Brewing if recipes.brewing.takes_reagent(stack.kind.id) => vec![3],
        Kind::Brewing if recipes.brewing.takes_input(stack.kind.id) => vec![0, 1, 2],
        Kind::Crafting => (1..10).chain(other).collect(),
        Kind::Stonecutter if recipes.cuts(stack.kind.id).next().is_some() => vec![0],
        Kind::Cartography if recipes.mapped(stack) => vec![0],
        Kind::Cartography if is_one_of(stack, &CHART_EXTRAS) => vec![1],
        // Anything else goes to the item slot, one of it.
        Kind::Enchanting if is_one_of(stack, &["lapis_lazuli"]) => vec![1],
        Kind::Enchanting => vec![0],
        // A single payment item goes into its slot while that is free.
        Kind::Beacon if stack.count == 1 && is_one_of(stack, &PAYMENT_ITEMS) => {
            std::iter::once(0).chain(other).collect()
        }
        Kind::Anvil => [0, 1].into_iter().chain(other).collect(),
        // What a plugin smiths is not listed.
        Kind::Smithing if open.claimed => [0, 1, 2].into_iter().chain(other).collect(),
        Kind::Smithing => {
            let place = (0..3).find(|at| recipes.smiths(*at, stack.kind.id));
            place.map_or(other, |at| vec![at])
        }
        Kind::Grindstone if recipes.grinding.as_ref().is_some_and(|g| g.takes(stack)) => {
            [0, 1].into_iter().chain(other).collect()
        }
        // A banner, a dye or a pattern item goes to its slot and nowhere else.
        Kind::Loom => {
            let weaving = recipes.weaving.as_ref();
            let place = (0..3).find(|at| weaving.is_some_and(|w| w.takes(*at, stack)));
            place.map_or(other, |at| vec![at])
        }
        Kind::Beacon
        | Kind::Brewing
        | Kind::Furnace(_)
        | Kind::Stonecutter
        | Kind::Cartography
        | Kind::Grindstone
        | Kind::Merchant(_) => other,
        _ => (0..upper).collect(),
    }
}

/// The slot of the player's window in which an item is worn.
pub(in crate::kernel::inventory) fn worn_slot(at: Equip) -> Option<usize> {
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
