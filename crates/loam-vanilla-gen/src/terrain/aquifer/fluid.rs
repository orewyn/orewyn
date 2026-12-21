//! The fluid of an aquifer centre, and the pressure between two of them.

use super::FluidStatus;
use super::noise_based::{NoiseBasedAquifer, similarity};
use crate::terrain::column::WAY_BELOW_MIN_Y;
use crate::terrain::{Block, Bound, Cell};
use crate::volume::Volume;

const SURFACE_OFFSETS: [[i32; 2]; 13] = [
    [0, 0],
    [-2, -1],
    [-1, -1],
    [0, -1],
    [1, -1],
    [-3, 0],
    [-2, 0],
    [-1, 0],
    [1, 0],
    [-2, 1],
    [-1, 1],
    [0, 1],
    [1, 1],
];

fn floor(v: f32) -> i32 {
    f64::from(v).floor() as i32
}

/// `Mth.lerp` on doubles.
fn lerp(a: f64, p0: f64, p1: f64) -> f64 {
    p0 + a * (p1 - p0)
}

/// `Mth.map`.
fn map(v: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
    lerp((v - from_min) / (from_max - from_min), to_min, to_max)
}

/// `Mth.clampedMap`.
fn clamped_map(v: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
    let f = (v - from_min) / (from_max - from_min);
    if f < 0.0 {
        to_min
    } else if f > 1.0 {
        to_max
    } else {
        lerp(f, to_min, to_max)
    }
}

impl NoiseBasedAquifer {
    pub(super) fn surface_level(&mut self, bx: i32, bz: i32) -> i32 {
        let (qx, qz) = ((bx >> 2) << 2, (bz >> 2) << 2);
        if let Some(v) = self.surface_cache.get(&(qx, qz)) {
            return *v;
        }
        let v = floor(self.c.surface_level.sample_value(qx, 0, qz));
        self.surface_cache.insert((qx, qz), v);
        v
    }

    pub(super) fn max_surface_level(
        &mut self,
        min_x: i32,
        min_z: i32,
        max_x: i32,
        max_z: i32,
    ) -> i32 {
        let (north_q, south_q) = (min_x >> 2, max_x >> 2);
        let (west_q, east_q) = (min_z >> 2, max_z >> 2);
        let mut volume = Volume::new(
            [
                (south_q - north_q + 1) as usize,
                1,
                (east_q - west_q + 1) as usize,
            ],
            [north_q << 2, 0, west_q << 2],
        );
        volume.step_x = 4;
        volume.step_z = 4;
        let buffer = Bound::sample_volume(&self.c.surface_level, &volume);
        let mut max_y = i32::MIN;
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                let level = floor(buffer[volume.index(x, 0, z)]);
                self.surface_cache
                    .insert((volume.block_x(x), volume.block_z(z)), level);
                max_y = max_y.max(level);
            }
        }
        max_y
    }

    pub(super) fn compute_fluid(&mut self, x: i32, y: i32, z: i32) -> FluidStatus {
        let global = self.picker.compute_fluid(x, y, z);
        let mut lowest = i32::MAX;
        let top = y + 12;
        let bottom = y - 12;
        let mut center_under_global = false;
        for offset in SURFACE_OFFSETS {
            let (sx, sz) = (x + (offset[0] << 4), z + (offset[1] << 4));
            let surface = self.surface_level(sx, sz);
            let adjusted = surface + 8;
            let start = offset == [0, 0];
            if start && bottom > adjusted {
                return global;
            }
            let pokes = top > adjusted;
            if pokes || start {
                let at_surface = self.picker.compute_fluid(sx, adjusted, sz);
                if !at_surface.at(adjusted).is_air() {
                    if start {
                        center_under_global = true;
                    }
                    if pokes {
                        return at_surface;
                    }
                }
            }
            lowest = lowest.min(surface);
        }
        let level = self.compute_surface_level(x, y, z, &global, lowest, center_under_global);
        let fluid_type = self.compute_fluid_type(x, y, z, &global, level);
        FluidStatus {
            fluid_level: level,
            fluid_type,
        }
    }

    fn compute_surface_level(
        &self,
        x: i32,
        y: i32,
        z: i32,
        global: &FluidStatus,
        lowest: i32,
        center_under_global: bool,
    ) -> i32 {
        let (partial, full);
        if self.c.exclusion.sample_value(x, y, z) > 0.0 {
            partial = -1.0;
            full = -1.0;
        } else {
            let distance = f64::from(lowest + 8 - y);
            let factor = if center_under_global {
                clamped_map(distance, 0.0, 64.0, 1.0, 0.0)
            } else {
                0.0
            };
            let noise =
                f64::from(self.c.fluid_level_floodedness.sample_value(x, y, z)).clamp(-1.0, 1.0);
            full = noise - map(factor, 1.0, 0.0, -0.3, 0.8);
            partial = noise - map(factor, 1.0, 0.0, -0.8, 0.4);
        }
        if full > 0.0 {
            global.fluid_level
        } else if partial > 0.0 {
            self.randomized_level(x, y, z, lowest)
        } else {
            WAY_BELOW_MIN_Y
        }
    }

    fn randomized_level(&self, x: i32, y: i32, z: i32, lowest: i32) -> i32 {
        let (cx, cy, cz) = (x.div_euclid(16), y.div_euclid(40), z.div_euclid(16));
        let middle = cy * 40 + 20;
        let spread = f64::from(self.c.fluid_level_spread.sample_value(cx, cy, cz) * 10.0_f32);
        let quantized = (spread / 3.0).floor() as i32 * 3;
        lowest.min(middle + quantized)
    }

    fn compute_fluid_type(
        &self,
        x: i32,
        y: i32,
        z: i32,
        global: &FluidStatus,
        level: i32,
    ) -> Block {
        if level <= -10 && level != WAY_BELOW_MIN_Y && !global.fluid_type.is("minecraft:lava") {
            let lava =
                self.c
                    .lava
                    .sample_value(x.div_euclid(64), y.div_euclid(40), z.div_euclid(64));
            if f64::from(lava).abs() > 0.3 {
                return Block::new("minecraft:lava");
            }
        }
        global.fluid_type.clone()
    }

    /// `calculatePressure`; `barrier` caches the barrier noise for this position.
    pub(super) fn pressure(
        &self,
        pos: [i32; 3],
        barrier: &mut Option<f64>,
        s1: &FluidStatus,
        s2: &FluidStatus,
    ) -> f64 {
        let y = pos[1];
        let (t1, t2) = (s1.at(y), s2.at(y));
        if (t1.is("minecraft:lava") && t2.is("minecraft:water"))
            || (t1.is("minecraft:water") && t2.is("minecraft:lava"))
        {
            return 2.0;
        }
        let diff = (s1.fluid_level.wrapping_sub(s2.fluid_level)).wrapping_abs();
        if diff == 0 {
            return 0.0;
        }
        let average = 0.5 * f64::from(s1.fluid_level.wrapping_add(s2.fluid_level));
        let above = f64::from(y) + 0.5 - average;
        let base = f64::from(diff) / 2.0;
        let edge = base - above.abs();
        let gradient = if above > 0.0 {
            let c = 0.0 + edge;
            if c > 0.0 { c / 1.5 } else { c / 2.5 }
        } else {
            let c = 3.0 + edge;
            if c > 0.0 { c / 3.0 } else { c / 10.0 }
        };
        let noise = if (-2.0..=2.0).contains(&gradient) {
            *barrier.get_or_insert_with(|| {
                f64::from(self.c.barrier.sample_value(pos[0], pos[1], pos[2]))
            })
        } else {
            0.0
        };
        2.0 * (noise + gradient)
    }

    pub(super) fn decide(
        &mut self,
        bx: i32,
        by: i32,
        bz: i32,
        density: f64,
        d: &[i32; 4],
        idx: &[usize; 4],
    ) -> Cell {
        let s1 = self.status(idx[0]);
        let sim12 = similarity(d[0], d[1]);
        let fluid = s1.at(by);
        if sim12 <= 0.0 {
            if sim12 >= Self::flowing() {
                let s2 = self.status(idx[1]);
                self.set_schedule(s1 != s2);
            } else {
                self.set_schedule(false);
            }
            return Cell::Block(fluid);
        }
        if fluid.is("minecraft:water")
            && self
                .picker
                .compute_fluid(bx, by - 1, bz)
                .at(by - 1)
                .is("minecraft:lava")
        {
            self.set_schedule(true);
            return Cell::Block(fluid);
        }
        let pos = [bx, by, bz];
        let mut barrier = None;
        let s2 = self.status(idx[1]);
        let b12 = sim12 * self.pressure(pos, &mut barrier, &s1, &s2);
        if density + b12 > 0.0 {
            self.set_schedule(false);
            return Cell::Solid;
        }
        let s3 = self.status(idx[2]);
        let sim13 = similarity(d[0], d[2]);
        if sim13 > 0.0 {
            let b13 = sim12 * sim13 * self.pressure(pos, &mut barrier, &s1, &s3);
            if density + b13 > 0.0 {
                self.set_schedule(false);
                return Cell::Solid;
            }
        }
        let sim23 = similarity(d[1], d[2]);
        if sim23 > 0.0 {
            let b23 = sim12 * sim23 * self.pressure(pos, &mut barrier, &s2, &s3);
            if density + b23 > 0.0 {
                self.set_schedule(false);
                return Cell::Solid;
            }
        }
        let flow = Self::flowing();
        let may12 = s1 != s2;
        let may23 = sim23 >= flow && s2 != s3;
        let may13 = sim13 >= flow && s1 != s3;
        if may12 || may23 || may13 {
            self.set_schedule(true);
        } else {
            let v = sim13 >= flow && similarity(d[0], d[3]) >= flow && s1 != self.status(idx[3]);
            self.set_schedule(v);
        }
        Cell::Block(fluid)
    }
}
