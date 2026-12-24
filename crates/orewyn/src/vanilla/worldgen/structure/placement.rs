//! Structure placements: which chunks of a set may hold a start, from the seed alone.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::data::{Catalog, biome_set};
use super::json::{full_id, int, path, text};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// How the frequency of a placement thins its chunks (`FrequencyReductionMethod`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reducer {
    /// `default`.
    Default,
    /// `legacy_type_1`, the pillager outpost.
    LegacyType1,
    /// `legacy_type_2`.
    LegacyType2,
    /// `legacy_type_3`.
    LegacyType3,
}

/// How chunks spread inside a random spread cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    /// Uniform.
    Linear,
    /// The mean of two draws.
    Triangular,
}

/// The chunks a placement proposes.
#[derive(Clone, Debug)]
pub enum Grid {
    /// `random_spread`: one chunk in each cell of `spacing` chunks.
    RandomSpread {
        /// The cell size.
        spacing: i32,
        /// The least distance to the next cell's chunk.
        separation: i32,
        /// The distribution inside the cell.
        spread: Spread,
    },
    /// `concentric_rings`: the strongholds.
    Rings {
        /// The ring distance unit, in chunks.
        distance: i32,
        /// The positions in the first ring.
        spread: i32,
        /// The number of positions.
        count: i32,
        /// The biomes a position moves to.
        preferred: BTreeSet<String>,
    },
}

/// One `StructurePlacement`.
#[derive(Clone, Debug)]
pub struct Placement {
    /// Where chunks are proposed.
    pub grid: Grid,
    /// The salt.
    pub salt: i32,
    /// The share of chunks that stay.
    pub frequency: f32,
    /// How they are picked.
    pub reducer: Reducer,
    /// Another set, and the distance in chunks within which this set is forbidden.
    pub exclusion: Option<(String, i32)>,
    /// The offset of the position that `locate` reports.
    pub locate_offset: [i32; 3],
}

impl Placement {
    pub(super) fn parse(root: &Path, v: &Value, what: &str) -> Result<Self, DataError> {
        let bad = |m: String| DataError::invalid(format!("structure set {what}: {m}"));
        let grid = match path(text(v, "type", what)?) {
            "random_spread" => Grid::RandomSpread {
                spacing: int(v, "spacing", what)?,
                separation: int(v, "separation", what)?,
                spread: match v["spread_type"].as_str() {
                    None | Some("linear") => Spread::Linear,
                    Some("triangular") => Spread::Triangular,
                    Some(o) => return Err(bad(format!("spread type {o}"))),
                },
            },
            "concentric_rings" => Grid::Rings {
                distance: int(v, "distance", what)?,
                spread: int(v, "spread", what)?,
                count: int(v, "count", what)?,
                preferred: biome_set(root, &v["preferred_biomes"])?,
            },
            o => return Err(bad(format!("placement type {o}"))),
        };
        let reducer = match v["frequency_reduction_method"].as_str() {
            None | Some("default") => Reducer::Default,
            Some("legacy_type_1") => Reducer::LegacyType1,
            Some("legacy_type_2") => Reducer::LegacyType2,
            Some("legacy_type_3") => Reducer::LegacyType3,
            Some(o) => return Err(bad(format!("reducer {o}"))),
        };
        let exclusion = match v.get("exclusion_zone") {
            None => None,
            Some(z) => Some((
                full_id(text(z, "other_set", what)?),
                int(z, "chunk_count", what)?,
            )),
        };
        let offset = |i: usize| java::l2i(v["locate_offset"][i].as_i64().unwrap_or(0));
        Ok(Self {
            grid,
            salt: int(v, "salt", what)?,
            frequency: java::d2f(v["frequency"].as_f64().unwrap_or(1.0)),
            reducer,
            exclusion,
            locate_offset: [offset(0), offset(1), offset(2)],
        })
    }
}

/// `WorldgenRandom.setLargeFeatureSeed`.
#[must_use]
pub fn large_feature_random(seed: i64, x: i32, z: i32) -> LegacyRandom {
    let mut random = LegacyRandom::new(seed);
    let (a, b) = (random.next_long(), random.next_long());
    random.set_seed(i64::from(x).wrapping_mul(a) ^ i64::from(z).wrapping_mul(b) ^ seed);
    random
}

/// `WorldgenRandom.setLargeFeatureWithSalt`.
fn salted_random(seed: i64, x: i32, z: i32, blend: i32) -> LegacyRandom {
    LegacyRandom::new(
        i64::from(x)
            .wrapping_mul(341_873_128_712)
            .wrapping_add(i64::from(z).wrapping_mul(132_897_987_541))
            .wrapping_add(seed)
            .wrapping_add(i64::from(blend)),
    )
}

/// `getPotentialStructureChunk`: the chunk that the cell of `(x, z)` proposes.
#[must_use]
pub fn potential_chunk(
    seed: i64,
    salt: i32,
    (spacing, separation, spread): (i32, i32, Spread),
    (x, z): (i32, i32),
) -> (i32, i32) {
    let (gx, gz) = (x.div_euclid(spacing), z.div_euclid(spacing));
    let mut random = salted_random(seed, gx, gz, salt);
    let limit = spacing - separation;
    let mut draw = || match spread {
        Spread::Linear => random.next_int_bounded(limit),
        Spread::Triangular => {
            let first = random.next_int_bounded(limit);
            i32::midpoint(first, random.next_int_bounded(limit))
        }
    };
    let (dx, dz) = (draw(), draw());
    (gx * spacing + dx, gz * spacing + dz)
}

/// Whether the frequency reducer keeps chunk `(x, z)`.
fn frequent_enough(p: &Placement, seed: i64, (x, z): (i32, i32)) -> bool {
    if p.frequency >= 1.0 {
        return true;
    }
    match p.reducer {
        // Vanilla passes the salt as the X of `setLargeFeatureWithSalt` here.
        Reducer::Default => salted_random(seed, p.salt, x, z).next_float() < p.frequency,
        Reducer::LegacyType1 => {
            let mixed = (x >> 4) ^ ((z >> 4) << 4);
            let mut random = LegacyRandom::new(i64::from(mixed) ^ seed);
            random.next_int();
            random.next_int_bounded(java::f2i(1.0 / p.frequency)) == 0
        }
        Reducer::LegacyType2 => salted_random(seed, x, z, 10_387_320).next_float() < p.frequency,
        Reducer::LegacyType3 => {
            large_feature_random(seed, x, z).next_double() < f64::from(p.frequency)
        }
    }
}

/// Answers where sets may start, for one seed. `on_ring` says whether a chunk is a ring
/// position of a ring set, by set index.
pub struct PlacementQuery<'a> {
    /// The data.
    pub catalog: &'a Catalog,
    /// The world seed.
    pub seed: i64,
    /// Whether a chunk is a ring position of a set.
    pub on_ring: &'a dyn Fn(usize, (i32, i32)) -> bool,
}

impl PlacementQuery<'_> {
    /// `StructurePlacement.isStructureChunk` of set `set`.
    #[must_use]
    pub fn is_structure_chunk(&self, set: usize, chunk: (i32, i32)) -> bool {
        let Some(s) = self.catalog.sets.get(set) else {
            return false;
        };
        let p = &s.placement;
        let proposed = match &p.grid {
            Grid::RandomSpread {
                spacing,
                separation,
                spread,
            } => {
                potential_chunk(self.seed, p.salt, (*spacing, *separation, *spread), chunk) == chunk
            }
            Grid::Rings { .. } => (self.on_ring)(set, chunk),
        };
        proposed && frequent_enough(p, self.seed, chunk) && !self.excluded(p, chunk)
    }

    fn excluded(&self, p: &Placement, (x, z): (i32, i32)) -> bool {
        let Some((other, range)) = &p.exclusion else {
            return false;
        };
        let Some(other) = self.catalog.set(other) else {
            return false;
        };
        (x - range..=x + range)
            .any(|tx| (z - range..=z + range).any(|tz| self.is_structure_chunk(other, (tx, tz))))
    }
}
