//! One generator for each world preset, since what a generator keeps holds only for one.

use std::sync::{Arc, PoisonError};

use orewyn_shared::world::Preset;
use orewyn_shared::world::provider::WorldCtx;

use super::VanillaGenerator;
use crate::vanilla::worldgen::stem::Stem;

impl VanillaGenerator {
    /// The generator that serves the preset of `world`; `None` when that is this one. Only
    /// the overworld has presets.
    pub(super) fn of(&self, world: &WorldCtx) -> Option<Arc<Self>> {
        if self.stem.id != Stem::OVERWORLD.id || world.preset == self.preset {
            return None;
        }
        let mut presets = self.presets.lock().unwrap_or_else(PoisonError::into_inner);
        let made = presets.entry(world.preset.clone()).or_insert_with(|| {
            let mut made = Self::for_stem(
                self.stem,
                self.dir.clone(),
                Arc::clone(&self.blocks),
                self.biomes.clone(),
            );
            made.encode = self.encode;
            made.encode_entity = self.encode_entity;
            made.preset = world.preset.clone();
            Arc::new(made)
        });
        Some(Arc::clone(made))
    }

    /// Says which block, biome or structure set of `preset` does not exist, so that a typing
    /// mistake stops the start.
    pub(super) fn check_preset(&self, preset: &Preset) -> Result<(), String> {
        let id = self.stem.id;
        let biome = match preset {
            Preset::SingleBiome(biome) => biome,
            Preset::Flat(flat) => {
                let unknown = flat
                    .layers
                    .iter()
                    .find(|l| self.blocks.state_id_or_default(&l.block, &[]).is_none());
                if let Some(layer) = unknown {
                    return Err(format!("{id}: unknown block `{}`", layer.block));
                }
                let sets = self.dir.join("data/minecraft/worldgen/structure_set");
                let unknown = flat.structure_sets.iter().flatten().find(|set| {
                    let name = set.strip_prefix("minecraft:").unwrap_or(set);
                    !sets.join(format!("{name}.json")).is_file()
                });
                if let Some(set) = unknown {
                    return Err(format!("{id}: unknown structure set `{set}`"));
                }
                &flat.biome
            }
            _ => return Ok(()),
        };
        match self.biomes.id(biome) {
            Some(_) => Ok(()),
            None => Err(format!("{id}: unknown biome `{biome}`")),
        }
    }
}
