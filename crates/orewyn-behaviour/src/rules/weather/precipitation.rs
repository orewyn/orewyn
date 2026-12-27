//! Snow and ice: where water freezes, where snow falls and how high it piles.

use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::random::RandomSource;

use super::WeatherLevels;
use crate::vanilla::rules::BlockPos;

/// What falls from the sky at a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Precipitation {
    /// Nothing, as in a desert.
    None,
    /// Rain.
    Rain,
    /// Snow.
    Snow,
}

/// What falls at `pos` in a biome, while it rains at all.
#[must_use]
pub fn precipitation(
    has_precipitation: bool,
    temperature: BiomeTemperature,
    pos: BlockPos,
    sea_level: i32,
) -> Precipitation {
    if !has_precipitation {
        Precipitation::None
    } else if temperature.cold_enough_to_snow(pos.x, pos.y, pos.z, sea_level) {
        Precipitation::Snow
    } else {
        Precipitation::Rain
    }
}

/// The facts about a block that freezing and snowing read. Vanilla takes the
/// biome of the first free block of a column for both: the ice forms in the
/// block under it, the snow in it.
#[derive(Debug, Clone, Copy)]
pub struct Spot {
    /// The block.
    pub pos: BlockPos,
    /// The sea level of the dimension.
    pub sea_level: i32,
    /// Whether the height is inside the dimension.
    pub inside_build_height: bool,
    /// The block light, 0 to 15.
    pub block_light: u8,
}

impl Spot {
    /// Too bright a spot neither freezes nor gets snow.
    fn dark(&self) -> bool {
        self.inside_build_height && self.block_light < 10
    }
}

/// Whether a block turns to ice. `water_source` says it is a source of water in
/// a liquid block; `surrounded` says that all four horizontal neighbours are
/// water, which keeps open water from freezing from the middle.
#[must_use]
pub fn freezes(
    temperature: BiomeTemperature,
    spot: Spot,
    water_source: bool,
    surrounded: bool,
) -> bool {
    let BlockPos { x, y, z } = spot.pos;
    temperature.cold_enough_to_snow(x, y, z, spot.sea_level)
        && spot.dark()
        && water_source
        && !surrounded
}

/// What is in the block that snow would take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnowSpot {
    /// Air.
    Air,
    /// Snow with this many layers.
    Snow(u8),
    /// Anything else.
    Other,
}

/// The snow layers a block gets while it rains, or `None` to leave it.
///
/// `can_survive` says that a snow layer would stay on the block below;
/// `max_height` is the rule `max_snow_accumulation_height`.
#[must_use]
pub fn snow_layers(
    has_precipitation: bool,
    temperature: BiomeTemperature,
    spot: Spot,
    current: SnowSpot,
    can_survive: bool,
    max_height: i32,
) -> Option<u8> {
    let falls = precipitation(has_precipitation, temperature, spot.pos, spot.sea_level);
    if max_height <= 0 || falls != Precipitation::Snow || !spot.dark() || !can_survive {
        return None;
    }
    match current {
        SnowSpot::Air => Some(1),
        SnowSpot::Snow(layers) => (i32::from(layers) < max_height.min(8)).then(|| layers + 1),
        SnowSpot::Other => None,
    }
}

/// Whether a chunk gets one of its snow and ice ticks: one chance in 48, tried
/// `random_tick_speed` times a tick.
pub fn is_precipitation_tick(random: &mut impl RandomSource) -> bool {
    random.next_int_bounded(48) == 0
}

/// Whether rain falls on a block: it rains, the block sees the sky, nothing
/// above it blocks motion (`surface_y` is the first free block of that
/// heightmap) and the biome has rain there.
#[must_use]
pub fn is_raining_at(
    levels: &WeatherLevels,
    pos: BlockPos,
    sees_sky: bool,
    surface_y: i32,
    falls: Precipitation,
) -> bool {
    levels.is_raining() && sees_sky && surface_y <= pos.y && falls == Precipitation::Rain
}
