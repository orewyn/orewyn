//! `Aquifer.NoiseBasedAquifer`: the lookup of the nearest aquifer centres.

use std::collections::BTreeMap;

use super::{FluidPicker, FluidStatus};
use crate::worldgen::density::Sampler;
use crate::worldgen::random::{PositionalFactory, RandomSource, WorldFactory};
use crate::worldgen::terrain::{Block, Cell};
use crate::worldgen::volume::Volume;

const FLOWING_UPDATE_SIMILARITY: f64 = -0.76; // similarity(10 * 10, 12 * 12)

/// The six density functions of `Aquifer.Config`.
#[derive(Clone)]
pub struct Config {
    /// `barrier`.
    pub barrier: Sampler,
    /// `fluid_level_floodedness`.
    pub fluid_level_floodedness: Sampler,
    /// `fluid_level_spread`.
    pub fluid_level_spread: Sampler,
    /// `lava`.
    pub lava: Sampler,
    /// `exclusion`.
    pub exclusion: Sampler,
    /// `surface_level`.
    pub surface_level: Sampler,
}

/// The aquifer of one chunk.
pub struct NoiseBasedAquifer {
    pub(super) c: Config,
    random: WorldFactory,
    pub(super) cache: Vec<Option<FluidStatus>>,
    locations: Vec<Option<[i32; 3]>>,
    pub(super) picker: Box<dyn FluidPicker>,
    schedule: bool,
    skip_sampling_above_y: i32,
    min_grid: [i32; 3],
    grid_size_x: i32,
    grid_size_z: i32,
    pub(super) surface_cache: BTreeMap<(i32, i32), i32>,
}

const fn grid_x(b: i32) -> i32 {
    b >> 4
}
pub(super) const fn from_grid_x(g: i32, o: i32) -> i32 {
    (g << 4) + o
}
fn grid_y(b: i32) -> i32 {
    b.div_euclid(12)
}
const fn from_grid_y(g: i32, o: i32) -> i32 {
    g.wrapping_mul(12).wrapping_add(o)
}

/// `similarity`: 1 at equal distances, falling by 1/25 for each unit of squared distance.
pub(super) fn similarity(d1: i32, d2: i32) -> f64 {
    1.0 - f64::from(d2.wrapping_sub(d1)) / 25.0
}

impl NoiseBasedAquifer {
    /// `Aquifer.Config.create`. `random` is the factory for `minecraft:aquifer`; `volume`
    /// is the chunk's volume.
    #[must_use]
    pub fn new(
        config: Config,
        random: WorldFactory,
        volume: &Volume,
        picker: Box<dyn FluidPicker>,
    ) -> Self {
        let min_x = volume.min_x;
        let max_x = volume.block_x(volume.size_x - 1);
        let min_y = volume.min_y;
        let max_y = volume.block_y(volume.size_y - 1);
        let min_z = volume.min_z;
        let max_z = volume.block_z(volume.size_z - 1);
        let min_grid = [grid_x(min_x - 5), grid_y(min_y + 1) - 1, grid_x(min_z - 5)];
        let max_grid_x = grid_x(max_x - 5) + 1;
        let max_grid_y = grid_y(max_y + 1) + 1;
        let max_grid_z = grid_x(max_z - 5) + 1;
        let grid_size_x = max_grid_x - min_grid[0] + 1;
        let grid_size_y = max_grid_y - min_grid[1] + 1;
        let grid_size_z = max_grid_z - min_grid[2] + 1;
        let total = (grid_size_x * grid_size_y * grid_size_z) as usize;
        let mut me = Self {
            c: config,
            random,
            cache: vec![None; total],
            locations: vec![None; total],
            picker,
            schedule: false,
            skip_sampling_above_y: 0,
            min_grid,
            grid_size_x,
            grid_size_z,
            surface_cache: BTreeMap::new(),
        };
        let max_surface = me.max_surface_level(
            from_grid_x(min_grid[0], 0),
            from_grid_x(min_grid[2], 0),
            from_grid_x(max_grid_x, 9),
            from_grid_x(max_grid_z, 9),
        );
        let adjusted = max_surface + 8;
        let skip_grid_y = grid_y(adjusted + 12) + 1;
        me.skip_sampling_above_y = from_grid_y(skip_grid_y, 11) - 1;
        me
    }

    fn index(&self, gx: i32, gy: i32, gz: i32) -> usize {
        let (x, y, z) = (
            gx - self.min_grid[0],
            gy - self.min_grid[1],
            gz - self.min_grid[2],
        );
        ((y * self.grid_size_z + z) * self.grid_size_x + x) as usize
    }

    pub(super) fn skip_sampling_above_y(&self) -> i32 {
        self.skip_sampling_above_y
    }

    /// Whether the last block needs a fluid update.
    #[must_use]
    pub fn should_schedule_fluid_update(&self) -> bool {
        self.schedule
    }

    /// `computeSubstance`.
    pub fn compute_substance(&mut self, bx: i32, by: i32, bz: i32, density: f64) -> Cell {
        if density > 0.0 {
            self.schedule = false;
            return Cell::Solid;
        }
        let global = self.picker.compute_fluid(bx, by, bz);
        if by > self.skip_sampling_above_y {
            self.schedule = false;
            return Cell::Block(global.at(by));
        }
        if global.at(by).is("minecraft:lava") {
            self.schedule = false;
            return Cell::Block(Block::lava());
        }
        let anchor = [grid_x(bx - 5), grid_y(by + 1), grid_x(bz - 5)];
        let mut d = [i32::MAX; 4];
        let mut idx = [0usize; 4];
        for x1 in 0..=1 {
            for y1 in -1..=1 {
                for z1 in 0..=1 {
                    let (gx, gy, gz) = (anchor[0] + x1, anchor[1] + y1, anchor[2] + z1);
                    let index = self.index(gx, gy, gz);
                    let loc = self.location(index, gx, gy, gz);
                    let (dx, dy, dz) = (loc[0] - bx, loc[1] - by, loc[2] - bz);
                    let nd = dx
                        .wrapping_mul(dx)
                        .wrapping_add(dy.wrapping_mul(dy))
                        .wrapping_add(dz.wrapping_mul(dz));
                    insert_nearest(&mut d, &mut idx, nd, index);
                }
            }
        }
        self.decide(bx, by, bz, density, &d, &idx)
    }

    fn location(&mut self, index: usize, gx: i32, gy: i32, gz: i32) -> [i32; 3] {
        if let Some(l) = self.locations[index] {
            return l;
        }
        let mut r = self.random.at(gx, gy, gz);
        let x = from_grid_x(gx, r.next_int_bounded(10));
        let y = from_grid_y(gy, r.next_int_bounded(9));
        let z = from_grid_x(gz, r.next_int_bounded(10));
        let l = [x, y, z];
        self.locations[index] = Some(l);
        l
    }

    pub(super) fn status(&mut self, index: usize) -> FluidStatus {
        if let Some(s) = &self.cache[index] {
            return s.clone();
        }
        let l = self.locations[index].unwrap_or([0; 3]);
        let s = self.compute_fluid(l[0], l[1], l[2]);
        self.cache[index] = Some(s.clone());
        s
    }

    pub(super) fn set_schedule(&mut self, v: bool) {
        self.schedule = v;
    }

    pub(super) fn flowing() -> f64 {
        FLOWING_UPDATE_SIMILARITY
    }
}

/// Inserts a distance into the four nearest, as the unrolled loop of vanilla does
/// (`>=`, so a later equal distance goes in front).
fn insert_nearest(d: &mut [i32; 4], idx: &mut [usize; 4], nd: i32, index: usize) {
    for slot in 0..4 {
        if d[slot] >= nd {
            for k in (slot + 1..4).rev() {
                d[k] = d[k - 1];
                idx[k] = idx[k - 1];
            }
            d[slot] = nd;
            idx[slot] = index;
            return;
        }
    }
}
