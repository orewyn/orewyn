//! Blocks that grow, spread, age and decay by themselves
//! ([ADR-0213](../../../../../../docs/adr/ADR-0213-growth-and-decay.md)).
//!
//! Each rule covers the random tick (and the scheduled tick that goes with it) of the blocks that
//! the table names, as in vanilla 26.4.1. The chances are vanilla's; the random numbers are not
//! (ADR-0188).

use orewyn_shared::world::behaviour::{Effect, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::families::fluid::Fluid;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

mod bamboo;
mod bonemeal;
mod column;
mod copper;
pub(crate) use copper::{ages as is_ageing_copper, is_copper, scraped, unaged};
mod crop;
mod cx;
mod decay;
mod eggs;
mod farmland;
mod minerals;
mod plants;
mod spread;
mod stem;
mod tree;
mod vine;

pub(crate) use bonemeal::{bonemeal, tree_now};
pub(crate) use cx::{Cx, Dice};
pub(crate) use decay::leaf_distance;
pub(crate) use tree::Trees;

/// The rules of one kind of growing block.
pub(crate) trait Growth: Sync {
    /// Whether the block takes random ticks.
    fn ticks(&self, _w: &World<'_>, _state: State) -> bool {
        true
    }

    /// One random tick of the block.
    fn random(&self, _cx: Cx<'_>, _dice: &mut Dice<'_>) -> Reaction {
        Reaction::default()
    }

    /// The delay of the scheduled tick that the block wants after it or a neighbour changed.
    fn wants_tick(&self, _cx: Cx<'_>) -> Option<u32> {
        None
    }

    /// `tick`.
    fn scheduled(&self, _cx: Cx<'_>, _dice: &mut Dice<'_>) -> Reaction {
        Reaction::default()
    }
}

/// Java classes and their rules. The first class that a block is of wins.
const TABLE: &[(&str, &dyn Growth)] = &[
    ("BeetrootBlock", &crop::Slow),
    ("TorchflowerCropBlock", &crop::Slow),
    ("CropBlock", &crop::Crop),
    ("PitcherCropBlock", &crop::Pitcher),
    ("NetherWartBlock", &crop::NetherWart),
    ("CocoaBlock", &crop::Cocoa),
    ("SweetBerryBushBlock", &crop::SweetBerry),
    ("StemBlock", &stem::Stem),
    ("FarmlandBlock", &farmland::Farmland),
    ("PathBlock", &farmland::Path),
    ("SugarCaneBlock", &column::SugarCane),
    ("CactusBlock", &column::Cactus),
    ("BambooSaplingBlock", &bamboo::Shoot),
    ("BambooStalkBlock", &bamboo::Stalk),
    ("GrowingPlantHeadBlock", &plants::Head),
    ("GrowingPlantBodyBlock", &plants::Body),
    ("MangrovePropaguleBlock", &tree::Propagule),
    ("SaplingBlock", &tree::Sapling),
    ("VineBlock", &vine::Vine),
    ("SpreadingSnowyBlock", &spread::Grass),
    ("NyliumBlock", &spread::Nylium),
    ("MushroomBlock", &spread::Mushroom),
    ("LeavesBlock", &decay::Leaves),
    ("FrostedIceBlock", &decay::FrostedIce),
    ("IceBlock", &decay::Ice),
    ("SnowLayerBlock", &decay::Snow),
    ("BuddingAmethystBlock", &minerals::BuddingAmethyst),
    ("TurtleEggBlock", &eggs::Turtle),
    ("SnifferEggBlock", &eggs::Sniffer),
];

/// The rules of the block of a state; `None` for a block that does not change by itself.
pub(crate) fn rules(w: &World<'_>, state: State) -> Option<&'static dyn Growth> {
    if is_ageing_copper(w.name(state)) {
        return Some(&copper::Copper);
    }
    TABLE
        .iter()
        .find(|(class, _)| w.is(state, class))
        .map(|(_, rules)| *rules)
}

/// Whether a block that loses its support breaks in a scheduled tick and not at once.
pub(crate) fn breaks_later(w: &World<'_>, state: State) -> bool {
    [
        "SugarCaneBlock",
        "CactusBlock",
        "BambooStalkBlock",
        "FarmlandBlock",
        "GrowingPlantBlock",
        "PathBlock",
        "BigDripleafStemBlock",
        "ChorusPlantBlock",
        "ChorusFlowerBlock",
        "HangingMossBlock",
    ]
    .iter()
    .any(|class| w.is(state, class))
}

/// The block at hand breaks by its tick: as vanilla breaks it, which players see and hear and which
/// leaves the fluid of the block.
pub(crate) fn destroyed(cx: Cx<'_>) -> Reaction {
    let left = Fluid::of(&cx.w, cx.state).map_or(cx.w.data.air, |f| f.state(&cx.w));
    let mut out = set(vec![(cx.pos, left)]);
    let effect = Effect::broken(cx.state).map(|e| (cx.pos, e));
    out.effects.extend(effect);
    out
}

/// Blocks that change with no event: ageing and decay.
pub(crate) fn set(blocks: Vec<(Pos, State)>) -> Reaction {
    Reaction {
        blocks,
        ..Reaction::default()
    }
}

/// Offsets `pos` by the three steps.
pub(crate) const fn off([x, y, z]: Pos, dx: i32, dy: i32, dz: i32) -> Pos {
    [
        x.saturating_add(dx),
        y.saturating_add(dy),
        z.saturating_add(dz),
    ]
}

/// Vanilla's `Direction.Plane.HORIZONTAL`.
pub(crate) const HORIZONTAL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

/// The name of a horizontal or vertical side, as block properties use it.
pub(crate) const fn side_name(side: Side) -> &'static str {
    match side {
        Side::Down => "down",
        Side::Up => "up",
        Side::North => "north",
        Side::South => "south",
        Side::West => "west",
        Side::East => "east",
    }
}
