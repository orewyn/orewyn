//! `MaterialSystem`: the noises and tables that the surface conditions read.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::noise::{Noise, NoiseStack};
use crate::vanilla::worldgen::random::{PositionalFactory, RandomSource, WorldFactory};
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::terrain::Block;

const BAND_COUNT: usize = 192;

/// `MaterialSystem`.
pub struct MaterialSystem {
    sea_level: i32,
    clay_bands: Vec<Block>,
    clay_bands_offset_noise: Arc<NoiseStack>,
    noise_random: WorldFactory,
    surface_noise: Arc<NoiseStack>,
    surface_secondary_noise: Arc<NoiseStack>,
}

impl MaterialSystem {
    /// The system of a world: `sea_level` from the noise settings, noises from `state`.
    ///
    /// # Errors
    /// When a noise file is missing or malformed.
    pub fn new(state: &RandomState, sea_level: i32) -> Result<Self, DataError> {
        let noise_random = *state.random();
        let mut band_random = noise_random.with_hash_of("minecraft:clay_bands");
        Ok(Self {
            sea_level,
            clay_bands: generate_bands(&mut band_random),
            clay_bands_offset_noise: state.noise("clay_bands_offset")?,
            noise_random,
            surface_noise: state.noise("surface")?,
            surface_secondary_noise: state.noise("surface_secondary")?,
        })
    }

    /// The sea level.
    #[must_use]
    pub fn sea_level(&self) -> i32 {
        self.sea_level
    }

    /// `getSurfaceDepth`: how deep the surface layers go at a column.
    #[must_use]
    pub fn surface_depth(&self, x: i32, z: i32) -> i32 {
        let noise = self.surface_noise.get3(f64::from(x), 0.0, f64::from(z));
        let jitter = self.noise_random.at(x, 0, z).next_double();
        java::d2i(f64::from(noise) * 2.75 + 3.0 + jitter * 0.25)
    }

    /// `getSurfaceSecondary`.
    #[must_use]
    pub fn surface_secondary(&self, x: i32, z: i32) -> f64 {
        f64::from(
            self.surface_secondary_noise
                .get3(f64::from(x), 0.0, f64::from(z)),
        )
    }

    /// `getBand`: the terracotta of the badlands at a position.
    #[must_use]
    pub fn band(&self, x: i32, y: i32, z: i32) -> Block {
        let noise = self
            .clay_bands_offset_noise
            .get3(f64::from(x), 0.0, f64::from(z));
        // `Math.round(float)`: floor(x + 0.5), exact in double.
        let offset = java::d2i((f64::from(noise * 4.0_f32) + 0.5).floor());
        let len = java::count(BAND_COUNT);
        // Java's `%` keeps the sign of the dividend; the sum below is never negative for
        // vanilla's noise range, and `rem_euclid` matches it there.
        self.clay_bands[((y + offset + len).rem_euclid(len)) as usize]
    }

    /// The positional factory that the surface rules draw from (the root factory of the world).
    #[must_use]
    pub fn noise_random(&self) -> &WorldFactory {
        &self.noise_random
    }
}

fn terracotta(color: &str) -> Block {
    Block::new(&format!("minecraft:{color}terracotta"))
}

fn generate_bands<R: RandomSource>(random: &mut R) -> Vec<Block> {
    let mut bands = vec![terracotta(""); BAND_COUNT];
    let mut i = 0;
    while i < BAND_COUNT {
        i += java::index(random.next_int_bounded(5)) + 1;
        if i < BAND_COUNT {
            bands[i] = terracotta("orange_");
        }
        i += 1;
    }
    make_bands(random, &mut bands, 1, terracotta("yellow_"));
    make_bands(random, &mut bands, 2, terracotta("brown_"));
    make_bands(random, &mut bands, 1, terracotta("red_"));
    let white_count = random.next_int_between_inclusive(9, 15);
    let (mut n, mut start) = (0, 0_usize);
    while n < white_count && start < BAND_COUNT {
        bands[start] = terracotta("white_");
        if start > 1 && random.next_boolean() {
            bands[start - 1] = terracotta("light_gray_");
        }
        if start + 1 < BAND_COUNT && random.next_boolean() {
            bands[start + 1] = terracotta("light_gray_");
        }
        n += 1;
        start += java::index(random.next_int_bounded(16)) + 4;
    }
    bands
}

fn make_bands<R: RandomSource>(random: &mut R, bands: &mut [Block], base_width: i32, state: Block) {
    let count = random.next_int_between_inclusive(6, 15);
    for _ in 0..count {
        let width = java::index(base_width + random.next_int_bounded(3));
        let start = java::index(random.next_int_bounded(java::count(BAND_COUNT)));
        for p in 0..width {
            if start + p < BAND_COUNT {
                bands[start + p] = state;
            }
        }
    }
}
