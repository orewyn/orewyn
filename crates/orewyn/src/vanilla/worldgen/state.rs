//! `RandomState`: the seed, and the noises made from it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::noise::{NoiseStack, NormalNoise, Normalization};
use crate::vanilla::worldgen::random::{
    Algorithm, LegacyRandom, PositionalFactory, RandomSource, WorldFactory, WorldRandom,
};

/// `VerticalAnchor.Context`: the height range that vertical anchors resolve against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchors {
    /// The lowest block Y.
    pub min_y: i32,
    /// The number of blocks from the lowest Y up.
    pub height: i32,
    /// The sea level.
    pub sea_level: i32,
}

impl Anchors {
    /// The overworld: Y -64 to 319, sea level 63.
    pub const OVERWORLD: Self = Self {
        min_y: -64,
        height: 384,
        sea_level: 63,
    };
}

/// The state that every worldgen step of one world shares.
pub struct RandomState {
    data: WorldgenData,
    seed: i64,
    anchors: Anchors,
    algorithm: Algorithm,
    random: WorldFactory,
    noises: Mutex<BTreeMap<String, Arc<NoiseStack>>>,
    /// Whether density functions compile with their blend functions.
    blends: bool,
}

impl RandomState {
    /// The state of a world with old chunks, whose density functions blend with them.
    #[must_use]
    pub fn blending(mut self) -> Self {
        self.blends = true;
        self
    }

    /// Whether [`Self::blending`] was asked for.
    #[must_use]
    pub fn blends(&self) -> bool {
        self.blends
    }

    /// The state for `seed`, with the Xoroshiro generator that the overworld uses.
    #[must_use]
    pub fn new(data: WorldgenData, seed: i64, anchors: Anchors) -> Self {
        Self::with_algorithm(data, seed, anchors, Algorithm::Xoroshiro)
    }

    /// The state for `seed` with the random algorithm of the noise settings.
    #[must_use]
    pub fn with_algorithm(
        data: WorldgenData,
        seed: i64,
        anchors: Anchors,
        algorithm: Algorithm,
    ) -> Self {
        let random = algorithm.new_random(seed).fork_positional();
        Self {
            data,
            seed,
            anchors,
            algorithm,
            random,
            noises: Mutex::new(BTreeMap::new()),
            blends: false,
        }
    }

    /// `createRandom(name)`: the source of a density function. The legacy algorithm seeds the
    /// blended terrain noise with the world seed alone.
    #[must_use]
    pub fn named_random(&self, name: &str) -> WorldRandom {
        if self.algorithm == Algorithm::Legacy && name == "minecraft:terrain" {
            self.algorithm.new_random(self.seed)
        } else {
            self.random.with_hash_of(name)
        }
    }

    /// The noise of a density function: [`Self::noise`], except that the two Nether climate
    /// noises are built the pre-1.18 way from the world seed, whatever the algorithm.
    ///
    /// # Errors
    /// When the noise file is missing or malformed.
    pub fn density_noise(&self, name: &str) -> Result<Arc<NoiseStack>, DataError> {
        let id = qualified(name);
        let offset = match id.as_str() {
            "minecraft:nether/temperature" => 0,
            "minecraft:nether/vegetation" => 1,
            _ => return self.noise(&id),
        };
        let parameters = noise_parameters(&*self.data.read("noise", &id)?, &id)?;
        let mut random = LegacyRandom::new(self.seed.wrapping_add(offset));
        parameters
            .create_for_legacy_nether_biome(&mut random)
            .map(Arc::new)
            .ok_or_else(|| DataError::invalid(format!("noise {id}: positive octaves")))
    }

    /// The world seed.
    #[must_use]
    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// The worldgen data.
    #[must_use]
    pub fn data(&self) -> &WorldgenData {
        &self.data
    }

    /// The vertical anchors.
    #[must_use]
    pub fn anchors(&self) -> Anchors {
        self.anchors
    }

    /// The positional factory that all noises and named random sources come from.
    #[must_use]
    pub fn random(&self) -> &WorldFactory {
        &self.random
    }

    /// `getOrCreateRandomFactory`: the positional factory for `name` (such as `minecraft:aquifer`).
    #[must_use]
    pub fn random_factory(&self, name: &str) -> WorldFactory {
        self.random.with_hash_of(name).fork_positional()
    }

    /// `getOrCreateNoise`: the noise `name` (such as `minecraft:temperature`), made once.
    ///
    /// # Errors
    /// When the noise file is missing or malformed.
    pub fn noise(&self, name: &str) -> Result<Arc<NoiseStack>, DataError> {
        let id = qualified(name);
        if let Some(found) = self
            .noises
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&id)
        {
            return Ok(Arc::clone(found));
        }
        let parameters = noise_parameters(&*self.data.read("noise", &id)?, &id)?;
        let stack = Arc::new(parameters.create(&mut self.random.with_hash_of(&id)));
        self.noises
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(id, Arc::clone(&stack));
        Ok(stack)
    }
}

/// `name` with the `minecraft` namespace when it has none.
fn qualified(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// Reads `NormalNoise.Parameters` from a noise JSON file.
pub(crate) fn noise_parameters(
    json: &serde_json::Value,
    id: &str,
) -> Result<NormalNoise, DataError> {
    let number = |key: &str, default: f64| {
        json.get(key)
            .map_or(Some(default), serde_json::Value::as_f64)
    };
    let bad = |what: &str| DataError::invalid(format!("noise {id}: bad {what}"));
    let base_amplitude = number("base_amplitude", 1.0).ok_or_else(|| bad("base_amplitude"))?;
    let base_octave = json
        .get("base_octave")
        .and_then(serde_json::Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| bad("base_octave"))?;
    let octave_count = json
        .get("octave_count")
        .map_or(Some(1), serde_json::Value::as_u64);
    let octave_count = usize::try_from(octave_count.ok_or_else(|| bad("octave_count"))?)
        .map_err(|_| bad("octave_count"))?;
    let normalization = match json.get("normalize") {
        None | Some(serde_json::Value::Bool(true)) => Normalization::Enabled,
        Some(serde_json::Value::Bool(false)) => Normalization::Disabled,
        Some(serde_json::Value::String(s)) if s == "legacy" => Normalization::Legacy,
        Some(_) => return Err(bad("normalize")),
    };
    let modifiers: Vec<f64> = match json.get("amplitude_modifiers") {
        None => Vec::new(),
        Some(v) => v
            .as_array()
            .and_then(|a| a.iter().map(serde_json::Value::as_f64).collect())
            .ok_or_else(|| bad("amplitude_modifiers"))?,
    };
    Ok(NormalNoise::new(
        base_amplitude,
        base_octave,
        octave_count,
        normalization,
        &modifiers,
    ))
}
