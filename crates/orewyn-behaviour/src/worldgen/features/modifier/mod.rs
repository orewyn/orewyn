//! Placement modifiers.

use crate::vanilla::worldgen::math::java;
use std::sync::OnceLock;

use self::scan::{count_on_every_layer, scan};
use super::heightmap::Heightmap;
use super::predicate::{BlockPredicate, Dir};
use super::provider::{HeightProvider, IntProvider};
use super::region::Region;
use super::registry::flag;
use crate::vanilla::worldgen::noise::{Noise, SimplexNoise};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource, WorldgenRandom};

mod cuboid;
mod parse;
mod scan;

/// The noise of biome colours and placement.
fn biome_info_noise() -> &'static SimplexNoise {
    static NOISE: OnceLock<SimplexNoise> = OnceLock::new();
    NOISE.get_or_init(|| SimplexNoise::new(&mut LegacyRandom::new(2345), true))
}

/// A `PlacementModifier`.
#[derive(Clone, Debug)]
pub enum Modifier {
    /// `biome`: the feature must be in the generation settings of the biome at the position.
    Biome,
    /// `in_square`.
    InSquare,
    /// `count`.
    Count(IntProvider),
    /// `count_on_every_layer`.
    CountOnEveryLayer(IntProvider),
    /// `heightmap`.
    Heightmap(Heightmap),
    /// `height_range`.
    HeightRange(HeightProvider),
    /// `block_predicate_filter`.
    Filter(BlockPredicate),
    /// `offset`.
    Offset(IntProvider, IntProvider, IntProvider),
    /// `rarity_filter`.
    Rarity(i32),
    /// `random_chance`.
    RandomChance(f32),
    /// `surface_water_depth_filter`.
    SurfaceWaterDepth(i32),
    /// `environment_scan`.
    EnvironmentScan {
        /// The direction to scan in.
        direction: Dir,
        /// The block that ends the scan.
        target: BlockPredicate,
        /// Blocks the scan may pass through.
        allowed: BlockPredicate,
        /// The most steps.
        max_steps: i32,
    },
    /// `noise_threshold_count`.
    NoiseThresholdCount {
        /// The threshold.
        level: f64,
        /// The count below it.
        below: i32,
        /// The count above it.
        above: i32,
    },
    /// `noise_based_count`.
    NoiseBasedCount {
        /// Count for noise 1.
        ratio: i32,
        /// Divides the position.
        factor: f64,
        /// Added to the noise.
        offset: f64,
    },
    /// `surface_relative_threshold_filter`.
    SurfaceRelative(Heightmap, i32, i32),
    /// `cuboid`: a box of positions, or only its faces and edges.
    Cuboid {
        /// The width and the length.
        xz_size: IntProvider,
        /// The height.
        y_size: IntProvider,
        /// Whether the edges of the box are included.
        edges: bool,
        /// Whether the positions inside the box are included.
        interior: bool,
    },
    /// `fixed_placement`.
    Fixed(Vec<[i32; 3]>),
    /// `randomly_selected`.
    RandomlySelected(Vec<Modifier>),
}

impl Modifier {
    /// `modify(context, random, origin, output)`. `biome_ok` answers the `biome` modifier.
    pub fn modify(
        &self,
        region: &mut Region,
        random: &mut WorldgenRandom,
        origin: [i32; 3],
        biome_ok: &dyn Fn(&Region, [i32; 3]) -> bool,
        out: &mut Vec<[i32; 3]>,
    ) {
        let [x, y, z] = origin;
        match self {
            Self::Biome => {
                if biome_ok(region, origin) {
                    out.push(origin);
                }
            }
            Self::InSquare => {
                let nx = random.next_int_bounded(16) + x;
                let nz = random.next_int_bounded(16) + z;
                out.push([nx, y, nz]);
            }
            Self::Count(c) => {
                for _ in 0..c.sample(random) {
                    out.push(origin);
                }
            }
            Self::CountOnEveryLayer(count) => {
                count_on_every_layer(region, random, origin, count, out);
            }
            Self::Heightmap(map) => {
                let height = region.height(*map, x, z);
                if height > region.min_y() {
                    out.push([x, height, z]);
                }
            }
            Self::HeightRange(h) => out.push([x, h.sample(random, region.anchors()), z]),
            Self::Filter(p) => {
                if p.test(region, origin) {
                    out.push(origin);
                }
            }
            Self::Offset(ox, oy, oz) => {
                let (dx, dy, dz) = (ox.sample(random), oy.sample(random), oz.sample(random));
                out.push([x + dx, y + dy, z + dz]);
            }
            Self::Rarity(chance) => {
                if random.next_float() < 1.0 / java::i2f(*chance) {
                    out.push(origin);
                }
            }
            Self::RandomChance(chance) => {
                if random.next_float() < *chance {
                    out.push(origin);
                }
            }
            _ => self.modify_rest(region, random, origin, biome_ok, out),
        }
    }

    /// The modifiers that filter by terrain and count by noise.
    fn modify_rest(
        &self,
        region: &mut Region,
        random: &mut WorldgenRandom,
        origin: [i32; 3],
        biome_ok: &dyn Fn(&Region, [i32; 3]) -> bool,
        out: &mut Vec<[i32; 3]>,
    ) {
        let [x, y, z] = origin;
        match self {
            Self::SurfaceWaterDepth(max) => {
                let floor = region.height(Heightmap::OceanFloor, x, z);
                let surface = region.height(Heightmap::WorldSurface, x, z);
                if surface - floor <= *max {
                    out.push(origin);
                }
            }
            Self::EnvironmentScan {
                direction,
                target,
                allowed,
                max_steps,
            } => {
                scan(region, origin, *direction, target, allowed, *max_steps, out);
            }
            Self::NoiseThresholdCount {
                level,
                below,
                above,
            } => {
                let noise =
                    f64::from(biome_info_noise().get2(f64::from(x) / 200.0, f64::from(z) / 200.0));
                let count = if noise < *level { *below } else { *above };
                for _ in 0..count {
                    out.push(origin);
                }
            }
            Self::NoiseBasedCount {
                ratio,
                factor,
                offset,
            } => {
                let noise = f64::from(
                    biome_info_noise().get2(f64::from(x) / factor, f64::from(z) / factor),
                );
                let count = java::d2i(((noise + offset) * f64::from(*ratio)).ceil());
                for _ in 0..count {
                    out.push(origin);
                }
            }
            Self::SurfaceRelative(map, min, max) => {
                let surface = i64::from(region.height(*map, x, z));
                if surface + i64::from(*min) <= i64::from(y)
                    && i64::from(y) <= surface + i64::from(*max)
                {
                    out.push(origin);
                }
            }
            Self::Cuboid {
                xz_size,
                y_size,
                edges,
                interior,
            } => {
                let height = y_size.sample(random);
                let size = [xz_size.sample(random), height, xz_size.sample(random)];
                cuboid::emit(origin, size, *edges, *interior, out);
            }
            Self::Fixed(positions) => {
                for p in positions {
                    if p[0] >> 4 == x >> 4 && p[2] >> 4 == z >> 4 {
                        out.push(*p);
                    }
                }
            }
            Self::RandomlySelected(list) => {
                let i = java::index(random.next_int_bounded(java::count(list.len())));
                list[i].modify(region, random, origin, biome_ok, out);
            }
            _ => {}
        }
    }
}
