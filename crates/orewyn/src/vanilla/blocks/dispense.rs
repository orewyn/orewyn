//! What the dispense behaviours of vanilla do to the block in front of a dispenser.

use orewyn_shared::world::behaviour::{Dispensed, ItemUse, Pos, Side, Used};

use super::families;
use super::families::fluid;
use super::level::World;

/// What a player would click for the same effect.
fn click<'a>(dispensed: &Dispensed<'a>, pos: Pos, side: Side) -> ItemUse<'a> {
    ItemUse {
        item: dispensed.item,
        clicked: Some((pos, side, [0.5; 3])),
        eyes: pos.map(f64::from),
        yaw: 0.0,
        pitch: 0.0,
        reach: 1.0,
    }
}

/// A click on the block in front, from the side of the dispenser.
pub(super) fn on_front<'a>(dispensed: &Dispensed<'a>) -> ItemUse<'a> {
    let front = dispensed.facing.from(dispensed.from);
    click(dispensed, front, dispensed.facing.opposite())
}

pub(super) fn dispense(w: &World<'_>, dispensed: &Dispensed<'_>) -> Used {
    match dispensed.item {
        // Lights beside the clicked side: in front of the dispenser.
        "minecraft:flint_and_steel" => {
            let used = click(dispensed, dispensed.from, dispensed.facing);
            families::fire::ignite::use_item(w, &used)
        }
        item => fluid::dispense(w, item, dispensed.facing.from(dispensed.from)),
    }
}
