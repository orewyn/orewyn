//! What rain, snow and cold do to blocks: ice on water, snow layers and filling cauldrons, and
//! whether rain falls on a block.

use orewyn_shared::world::behaviour::{BlockView, Falls, Pos, Side, Weathers};
use orewyn_shared::world::game_rules::MAX_SNOW_ACCUMULATION_HEIGHT;
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickRandom};

use super::VanillaBlocks;
use super::biomes::Climate;
#[cfg(feature = "instance")]
use super::data::Data;
use super::families;
use super::level::World;
use crate::vanilla::rules::BlockPos;
use crate::vanilla::rules::weather::SnowSpot;
use crate::vanilla::rules::weather::{Precipitation, Spot, freezes, precipitation, snow_layers};
use crate::vanilla::worldgen::features::flag;

/// The sea level of the dimensions that have weather.
// ponytail: the overworld's, also for a custom generator. Upgrade path: ask the generator.
const SEA_LEVEL: i32 = 63;

impl Weathers for VanillaBlocks {
    fn rains_at(&self, view: &dyn BlockView, pos: Pos) -> bool {
        self.world(view).rains_at(pos)
    }

    fn falls_at(&self, view: &dyn BlockView, pos: Pos) -> Falls {
        self.world(view).falls_now(pos)
    }

    fn weather_tick(&self, view: &dyn BlockView, top: Pos, random: &mut TickRandom) -> Reaction {
        self.weathered(view, top, random)
    }
}

impl Climate {
    /// What falls from the sky at `pos`.
    fn falls(self, [x, y, z]: Pos) -> Precipitation {
        let at = BlockPos::new(x, y, z);
        precipitation(self.has_precipitation, self.temperature, at, SEA_LEVEL)
    }
}

#[cfg(feature = "instance")]
impl Data {
    /// Whether rain, not snow, falls at `pos` in the biome named `biome`.
    pub(crate) fn rainy(&self, biome: &str, pos: Pos) -> bool {
        let climate = self.biome_climates.get(biome);
        climate.is_some_and(|c| c.falls(pos) == Precipitation::Rain)
    }
}

impl World<'_> {
    fn climate(&self, pos: Pos) -> Option<Climate> {
        let id = self.view.biome(pos)? as usize;
        self.data.climates.get(id).copied().flatten()
    }

    fn falls(&self, pos: Pos) -> Precipitation {
        let climate = self.climate(pos);
        climate.map_or(Precipitation::None, |c| c.falls(pos))
    }

    /// Whether rain falls on a block: as in vanilla.
    pub(crate) fn rains_at(&self, pos: Pos) -> bool {
        let [x, y, z] = pos;
        self.view.raining()
            && self.view.motion_surface(x, z).is_some_and(|top| top <= y)
            && self.falls(pos) == Precipitation::Rain
    }

    /// What the sky drops at `pos` now.
    pub(super) fn falls_now(&self, pos: Pos) -> Falls {
        match self.falls(pos) {
            _ if !self.view.raining() => Falls::Nothing,
            Precipitation::Rain => Falls::Rain,
            Precipitation::Snow => Falls::Snow,
            Precipitation::None => Falls::Nothing,
        }
    }

    fn spot(&self, pos: Pos) -> Spot {
        let [x, y, z] = pos;
        Spot {
            pos: BlockPos::new(x, y, z),
            sea_level: SEA_LEVEL,
            inside_build_height: self.view.state(pos).is_some(),
            block_light: self.view.light(pos).map_or(0, |(_, block)| block),
        }
    }

    /// Whether the water at `pos` turns to ice.
    fn freezes_at(&self, pos: Pos, climate: Climate) -> bool {
        let surrounded = [Side::North, Side::South, Side::West, Side::East]
            .iter()
            .all(|side| self.flag(self.get(side.from(pos)), flag::FLUID));
        self.name(self.get(pos)) == "minecraft:water"
            && freezes(
                climate.temperature,
                self.spot(pos),
                self.water_source(pos),
                surrounded,
            )
    }

    fn snow_survives(&self, below: Pos) -> bool {
        let support = self.get(below);
        !self.tagged(support, "cannot_support_snow_layer")
            && (self.tagged(support, "support_override_snow_layer")
                || self.flag(support, flag::FULL_COLLISION)
                || (self.name(support) == "minecraft:snow" && self.prop(support, "layers") == "8"))
    }

    /// The snow that falls into the block at `top`.
    fn snowed(&self, top: Pos, climate: Climate) -> Option<u32> {
        let there = self.view.state(top)?;
        let current = match self.name(there) {
            "minecraft:snow" => SnowSpot::Snow(self.prop(there, "layers").parse().ok()?),
            _ if self.flag(there, flag::AIR) => SnowSpot::Air,
            _ => SnowSpot::Other,
        };
        let layers = snow_layers(
            climate.has_precipitation,
            climate.temperature,
            self.spot(top),
            current,
            self.snow_survives(Side::Down.from(top)),
            self.view.game_rules().int(MAX_SNOW_ACCUMULATION_HEIGHT),
        )?;
        let base = match current {
            SnowSpot::Air => self.data.states.default_state("minecraft:snow")?,
            _ => there,
        };
        Some(self.with(base, "layers", &layers.to_string()))
    }
}

/// One weather tick of the column whose first free block is `top`.
pub(super) fn tick(w: &World<'_>, top: Pos, random: &mut TickRandom) -> Reaction {
    let mut reaction = Reaction::default();
    let Some(climate) = w.climate(top) else {
        return reaction;
    };
    let below = Side::Down.from(top);
    let frozen = w.freezes_at(below, climate);
    let forms = |pos, state| Change {
        cause: Cause::Form,
        from: pos,
        blocks: vec![(pos, state)],
    };
    if frozen && let Some(ice) = w.data.states.default_state("minecraft:ice") {
        reaction.changes.push(forms(below, ice));
    }
    if !w.view.raining() {
        return reaction;
    }
    // Ice holds no snow, and the water that just froze is ice.
    if !frozen {
        let snow = w.snowed(top, climate).map(|s| forms(top, s));
        reaction.changes.extend(snow);
        let filled = families::filled(w, below, w.falls(below), random);
        reaction.blocks.extend(filled.map(|s| (below, s)));
    }
    reaction
}
