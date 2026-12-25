//! One generator for each world preset, since what a generator keeps holds only for one.

use std::sync::{Arc, PoisonError};

use orewyn_shared::world::Preset;
use orewyn_shared::world::provider::{OldChunk, OldChunks, WorldCtx};

use super::VanillaGenerator;
use crate::vanilla::worldgen::blending::OldTerrain;
use crate::vanilla::worldgen::stem::Stem;

impl VanillaGenerator {
    /// The generator that serves the preset of `world`; `None` when that is this one. Only
    /// the overworld has presets.
    pub(super) fn of(&self, world: &WorldCtx) -> Option<Arc<Self>> {
        if self.stem.id != Stem::OVERWORLD.id || self.old.is_some() {
            return None;
        }
        let blended = self.blended.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = blended.get(&world.world) {
            return Some(Arc::clone(made));
        }
        if world.preset == self.preset {
            return None;
        }
        let mut presets = self.presets.lock().unwrap_or_else(PoisonError::into_inner);
        let made = presets
            .entry(world.preset.clone())
            .or_insert_with(|| Arc::new(self.copy_for(world.preset.clone())));
        Some(Arc::clone(made))
    }

    /// A generator like this one for `preset`, with caches of its own.
    fn copy_for(&self, preset: Preset) -> Self {
        let mut made = Self::for_stem(
            self.stem,
            self.dir.clone(),
            Arc::clone(&self.blocks),
            self.biomes.clone(),
        );
        made.encode = self.encode;
        made.encode_entity = self.encode_entity;
        made.read_entity = self.read_entity;
        made.read_mob = self.read_mob;
        made.preset = preset;
        made
    }

    /// Makes the generator that serves `world` blend with the old chunks in `storage`.
    /// Only the overworld has old terrain to blend with.
    pub(super) fn blend(&self, world: &WorldCtx, storage: Arc<dyn OldChunks>) {
        if self.stem.id != Stem::OVERWORLD.id || !storage.may_hold_old_chunks(&world.world) {
            return;
        }
        let old = OldTerrain::new(storage, world.world.clone(), &self.dir, self.biomes.clone());
        let mut made = self.copy_for(world.preset.clone());
        made.old = Some(Arc::new(old));
        let mut blended = self.blended.lock().unwrap_or_else(PoisonError::into_inner);
        blended.insert(world.world.clone(), Arc::new(made));
    }

    /// The old chunk at `pos` in the world that this generator blends with.
    pub(super) fn old_chunk(&self, pos: (i32, i32)) -> Option<Arc<OldChunk>> {
        self.old.as_ref()?.chunk(pos)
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
