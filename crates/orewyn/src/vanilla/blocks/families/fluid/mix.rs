//! Vanilla's `LiquidBlock.shouldSpreadLiquid`: lava that touches water turns to obsidian or
//! cobblestone, and to basalt between soul soil and blue ice.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{Fluid, Kind};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The sides that lava looks for water on, in vanilla's order: the opposites of
/// `POSSIBLE_FLOW_DIRECTIONS`.
const AROUND: [Side; 5] = [Side::Up, Side::North, Side::South, Side::West, Side::East];

/// What a lava block at `pos` turns into, if anything.
pub(crate) fn mixed(w: &World<'_>, pos: Pos, state: State) -> Option<State> {
    let lava = Fluid::of(w, state).filter(|f| f.kind == Kind::Lava)?;
    if !w.is(state, "LiquidBlock") {
        return None;
    }
    let on_soul_soil = w.name(w.get(Side::Down.from(pos))) == "minecraft:soul_soil";
    let block = |name: &str| w.data.states.default_state(name);
    for side in AROUND {
        let there = w.get(side.from(pos));
        if Fluid::of(w, there).is_some_and(|f| f.kind == Kind::Water) {
            return block(if lava.source {
                "minecraft:obsidian"
            } else {
                "minecraft:cobblestone"
            });
        }
        if on_soul_soil && w.name(there) == "minecraft:blue_ice" {
            return block("minecraft:basalt");
        }
    }
    None
}
