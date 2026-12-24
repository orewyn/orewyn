//! The blenders of the chunks that this generator makes, and the noise biomes of a world
//! with old chunks.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use super::TerrainGenerator;
use crate::vanilla::worldgen::blending::{self, Blender, OldTerrain};
use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::noise::NoiseStack;
use crate::vanilla::worldgen::random::XoroshiroRandom;
use crate::vanilla::worldgen::state::noise_parameters;
use orewyn_shared::world::Dimension;

/// The most blenders kept: those of the chunks around the ones being made.
const BLENDERS: usize = 64;

type Blenders = BTreeMap<(i32, i32), Option<Rc<Blender>>>;

/// What a generator of a world with old chunks keeps.
pub(crate) struct Blending {
    pub(crate) old: Arc<OldTerrain>,
    /// `Blender.SHIFT_NOISE`: the offset noise, seeded with 42 in every world.
    shift: Arc<NoiseStack>,
    blenders: RefCell<Blenders>,
}

impl Blending {
    pub(super) fn new(data: &WorldgenData, old: Arc<OldTerrain>) -> Result<Self, DataError> {
        let id = "minecraft:offset";
        let noise = noise_parameters(&*data.read("noise", id)?, id)?;
        Ok(Self {
            old,
            shift: Arc::new(noise.create(&mut XoroshiroRandom::new(42))),
            blenders: RefCell::default(),
        })
    }
}

/// The quarts of a chunk as `(x, y, z)`, x and z in the chunk, ordered by X, then Z, then Y.
fn quarts(extent: Dimension) -> impl Iterator<Item = (i32, i32, i32)> {
    let ys = extent.min_y >> 2..(extent.min_y + extent.height) >> 2;
    (0..4)
        .flat_map(|x| (0..4).map(move |z| (x, z)))
        .flat_map(move |(x, z)| ys.clone().map(move |y| (x, y, z)))
}

impl TerrainGenerator {
    /// The blender of the chunk at `pos`: `None` in a world without old chunks, and away
    /// from them.
    pub(super) fn blender(&self, pos: (i32, i32)) -> Result<Option<Rc<Blender>>, DataError> {
        let Some(blend) = &self.blend else {
            return Ok(None);
        };
        if let Some(found) = blend.blenders.borrow().get(&pos) {
            return Ok(found.clone());
        }
        let made = Blender::of(&blend.old, pos, &blend.shift)
            .map_err(DataError::invalid)?
            .map(Rc::new);
        let mut blenders = blend.blenders.borrow_mut();
        if blenders.len() >= BLENDERS {
            blenders.clear();
        }
        blenders.insert(pos, made.clone());
        Ok(made)
    }

    /// The noise biomes of every quart of a chunk, ordered by X, then Z, then Y: those that
    /// an old chunk holds, else those of the noise, but for where an old biome is near.
    pub(in crate::vanilla::worldgen::terrain) fn blended_biomes(
        &self,
        (cx, cz): (i32, i32),
    ) -> Vec<Arc<str>> {
        // What fails here fails again, with its error, when the chunk takes its blender.
        let blend = self.blend.as_ref();
        let old = blend.and_then(|b| Some((b, b.old.chunk((cx, cz)).ok()??)));
        if let Some((blend, old)) = old {
            return quarts(old.chunk.dimension)
                .map(|(x, y, z)| {
                    let id = old.chunk.biome(cx * 16 + x * 4, y * 4, cz * 16 + z * 4);
                    let name = id.and_then(|id| blend.old.biomes.name(id));
                    Arc::from(name.unwrap_or("minecraft:plains"))
                })
                .collect();
        }
        // Vanilla reads the climate of noise biomes without a blender.
        let mut biomes = blending::with(None, || self.climate_biomes(cx, cz));
        if let Ok(Some(blender)) = self.blender((cx, cz)) {
            for (biome, (x, y, z)) in biomes.iter_mut().zip(quarts(self.stem.dimension)) {
                if let Some(old) = blender.biome(cx * 4 + x, y, cz * 4 + z) {
                    *biome = old;
                }
            }
        }
        biomes
    }
}
