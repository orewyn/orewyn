//! `Blender`: what the old chunks within 7 chunks of one new chunk do to it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::carve::{length2, length3};
use super::data::BlendingData;
use super::old::OldTerrain;
use super::order::iteration_order;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::noise::{Noise, NoiseStack};

/// Heights and biomes reach this many cells of 4 blocks.
const RANGE: i32 = 27;
/// And so does the data of the chunks within this many chunks.
const RANGE_CHUNKS: i32 = 7;

type Chunks = Vec<((i32, i32), Arc<BlendingData>)>;

/// What the blend of the final density is at one cell.
#[derive(Clone, Copy)]
enum Density {
    /// An old column lies here.
    Fixed(f32),
    /// No old column is near.
    Noise,
    /// The weight of the noise, and the old density nearby.
    Mix(f64, f64),
}

/// The blender of one new chunk.
pub struct Blender {
    /// The old chunks that heights and biomes come from, in vanilla's order.
    all: Chunks,
    /// Those next to the chunk, which densities come from.
    near: Chunks,
    by_pos: BTreeMap<(i32, i32), Arc<BlendingData>>,
    /// The old chunks among the eight around this one, which carvers keep away from.
    pub(super) sides: Vec<((i32, i32), Arc<BlendingData>)>,
    pub(super) shift: Arc<NoiseStack>,
    offsets: RefCell<BTreeMap<(i32, i32), (f32, f32)>>,
    densities: RefCell<BTreeMap<(i32, i32, i32), Density>>,
}

fn in_vanilla_order(chunks: &Chunks) -> Chunks {
    let keys: Vec<(i32, i32)> = chunks.iter().map(|(pos, _)| *pos).collect();
    iteration_order(&keys)
        .into_iter()
        .map(|i| (chunks[i].0, Arc::clone(&chunks[i].1)))
        .collect()
}

impl Blender {
    /// The blender of the chunk at `(cx, cz)`, or `None` if no old chunk is near it.
    ///
    /// # Errors
    /// When an old chunk cannot be read.
    pub fn of(
        old: &OldTerrain,
        (cx, cz): (i32, i32),
        shift: &Arc<NoiseStack>,
    ) -> Result<Option<Self>, String> {
        let (mut all, mut near, mut sides) = (Vec::new(), Vec::new(), Vec::new());
        let reach = -RANGE_CHUNKS..=RANGE_CHUNKS;
        for dx in reach.clone() {
            for dz in reach.clone() {
                if dx * dx + dz * dz > (RANGE_CHUNKS + 1) * (RANGE_CHUNKS + 1) {
                    continue;
                }
                let pos = (cx + dx, cz + dz);
                let Some(data) = old.data(pos)? else {
                    continue;
                };
                all.push((pos, Arc::clone(&data)));
                if dx.abs() <= 1 && dz.abs() <= 1 {
                    near.push((pos, Arc::clone(&data)));
                    if (dx, dz) != (0, 0) {
                        sides.push(((dx, dz), data));
                    }
                }
            }
        }
        if all.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self {
            by_pos: all.iter().map(|(p, d)| (*p, Arc::clone(d))).collect(),
            all: in_vanilla_order(&all),
            near: in_vanilla_order(&near),
            sides,
            shift: Arc::clone(shift),
            offsets: RefCell::default(),
            densities: RefCell::default(),
        }))
    }

    /// `getBlendingDataValue`: what an old chunk holds at exactly this cell, also from the
    /// far side of the chunk before.
    fn fixed(
        &self,
        (x, z): (i32, i32),
        value: impl Fn(&BlendingData, i32, i32) -> Option<f32>,
    ) -> Option<f32> {
        let (cx, cz) = (x >> 2, z >> 2);
        let at = |cx: i32, cz: i32| {
            let data = self.by_pos.get(&(cx, cz))?;
            value(data, x - cx * 4, z - cz * 4)
        };
        let (min_x, min_z) = (x.rem_euclid(4) == 0, z.rem_euclid(4) == 0);
        at(cx, cz)
            .or_else(|| (min_x && min_z).then(|| at(cx - 1, cz - 1)).flatten())
            .or_else(|| min_x.then(|| at(cx - 1, cz)).flatten())
            .or_else(|| min_z.then(|| at(cx, cz - 1)).flatten())
    }

    /// The `blend_alpha` and `blend_offset` of the column of block `(x, z)`.
    #[must_use]
    pub fn alpha_and_offset(&self, x: i32, z: i32) -> (f32, f32) {
        let cell = (x >> 2, z >> 2);
        if let Some(found) = self.offsets.borrow().get(&cell) {
            return *found;
        }
        let found = self.compute_offset(cell);
        self.offsets.borrow_mut().insert(cell, found);
        found
    }

    fn compute_offset(&self, (x, z): (i32, i32)) -> (f32, f32) {
        if let Some(height) = self.fixed((x, z), BlendingData::height) {
            return (0.0, offset_of(f64::from(height)));
        }
        let (mut total, mut heights, mut closest) = (0.0, 0.0, f64::INFINITY);
        for ((cx, cz), data) in &self.all {
            for (tx, tz, height) in data.heights() {
                let distance = f64::from(length2(x - cx * 4 - tx, z - cz * 4 - tz));
                if distance <= f64::from(RANGE) {
                    closest = f64::min(closest, distance);
                    let weight = 1.0 / (distance * distance * distance * distance);
                    heights += f64::from(height) * weight;
                    total += weight;
                }
            }
        }
        if closest.is_infinite() {
            return (1.0, 0.0);
        }
        let alpha = (closest / f64::from(RANGE + 1)).clamp(0.0, 1.0);
        let alpha = 3.0 * alpha * alpha - 2.0 * alpha * alpha * alpha;
        (java::d2f(alpha), offset_of(heights / total))
    }

    /// The `blend_density` of `noise` at a block.
    #[must_use]
    pub fn density(&self, x: i32, y: i32, z: i32, noise: f32) -> f32 {
        // Java's division rounds towards zero.
        let cell = (x >> 2, y / 8, z >> 2);
        let found = self.densities.borrow().get(&cell).copied();
        let found = found.unwrap_or_else(|| {
            let found = self.compute_density(cell);
            self.densities.borrow_mut().insert(cell, found);
            found
        });
        match found {
            Density::Fixed(old) => old,
            Density::Noise => noise,
            Density::Mix(alpha, old) => java::d2f(old + alpha * (f64::from(noise) - old)),
        }
    }

    fn compute_density(&self, (x, y, z): (i32, i32, i32)) -> Density {
        if let Some(density) = self.fixed((x, z), |d, x, z| d.density(x, y, z)) {
            return Density::Fixed(density);
        }
        let (mut total, mut sum, mut closest) = (0.0, 0.0, f64::INFINITY);
        for ((cx, cz), data) in &self.near {
            for (tx, ty, tz, density) in data.densities(y - 1, y + 1) {
                let distance = f64::from(length3(x - cx * 4 - tx, (y - ty) * 2, z - cz * 4 - tz));
                if distance <= 2.0 {
                    closest = f64::min(closest, distance);
                    let weight = 1.0 / (distance * distance * distance * distance);
                    sum += f64::from(density) * weight;
                    total += weight;
                }
            }
        }
        if closest.is_infinite() {
            Density::Noise
        } else {
            Density::Mix((closest / 3.0).clamp(0.0, 1.0), sum / total)
        }
    }

    /// The old biome that the quart takes instead of its own, if one is near enough.
    #[must_use]
    pub fn biome(&self, x: i32, y: i32, z: i32) -> Option<Arc<str>> {
        let mut closest: Option<(f32, &Arc<str>)> = None;
        for ((cx, cz), data) in &self.all {
            for (tx, tz, biome) in data.biomes(y) {
                let distance = length2(x - cx * 4 - tx, z - cz * 4 - tz);
                if distance <= java::i2f(RANGE) && closest.is_none_or(|(d, _)| distance < d) {
                    closest = Some((distance, biome));
                }
            }
        }
        let (distance, biome) = closest?;
        let shift = self.shift.get3(f64::from(x), 0.0, f64::from(z)) * 12.0;
        let alpha = ((distance + shift) / java::i2f(RANGE + 1)).clamp(0.0, 1.0);
        (alpha <= 0.5).then(|| Arc::clone(biome))
    }
}

/// `heightToOffset`: the terrain offset that puts the surface at `height`.
fn offset_of(height: f64) -> f32 {
    let target = height + 0.5;
    let in_cell = target.rem_euclid(8.0);
    java::d2f(
        (32.0 * (target - 128.0) - 3.0 * (target - 120.0) * in_cell + 3.0 * in_cell * in_cell)
            / (128.0 * (32.0 - 3.0 * in_cell)),
    )
}
