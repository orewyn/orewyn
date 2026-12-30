//! `vanilla:spawning`: the natural spawn cycle of 26.4.1, as vanilla runs it: categories, caps,
//! spawn costs, the lists of each biome, the rules for light and block, and despawning
//! ([ADR-0275](../../../../../docs/adr/ADR-0275-the-spawn-cycle.md)).
//!
//! `ponytail:` no mob gets random gear (the mob milestones), and the world is at normal difficulty
//! with no thunder, as the kernel is.

mod biomes;
mod commit;
mod cycle;
mod data;
mod error;
mod generation;
mod kinds;
mod light;
mod listed;
mod looks;
mod pick;
mod place;
mod plugin;
mod rules;
mod spawner;
mod states;
mod structures;
mod tags;
mod tally;
#[cfg(test)]
mod tests;
mod types;
mod variants;

use orewyn_shared::world::{BlockPos, Vec3};
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::mobs::NativeMobs;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::spawning::{
    ChunkBounds, Cycle, Fate, Group, Looks, NewMob, SpawnView, Spawning, Watched,
};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, ChunkPos};

pub use error::SpawnDataError;
pub use orewyn_shared::world::spawning::Category;

use crate::vanilla::worldgen::math::java::d2i;
use data::Data;

/// Blocks around a player within which no mob despawns.
const NO_DESPAWN_DISTANCE: u16 = 32;

/// The spawn cycle of vanilla.
pub struct VanillaSpawning {
    data: Arc<Data>,
    /// The lists of a plugin's mobs, which replace those of the data.
    listed: Option<listed::Listed>,
    blocks: Arc<BlockRegistry>,
    physics: Arc<dyn Physics>,
    /// Whether vanilla's own lists spawn, or only the rules of plugins.
    natural: bool,
}

impl VanillaSpawning {
    /// Reads `reports/spawn.json`, the biomes, dimension types and tags of the vanilla data
    /// of one version, in `dir`. `physics` answers for the shapes of blocks.
    ///
    /// # Errors
    ///
    /// A file is missing, or does not hold what `cargo xtask extract-data` writes.
    pub fn load(
        dir: &Path,
        tags: &orewyn_datapack::Tags,
        blocks: Arc<BlockRegistry>,
        biomes: &BiomeRegistry,
        physics: Arc<dyn Physics>,
    ) -> Result<Self, SpawnDataError> {
        Ok(Self {
            data: Arc::new(Data::load(dir, tags, &blocks, biomes)?),
            listed: None,
            blocks,
            physics,
            natural: true,
        })
    }

    /// Spawns only what the rules of plugins name, none of vanilla's biomes and structures.
    #[must_use]
    pub fn only_rules(mut self) -> Self {
        self.natural = false;
        self
    }

    /// The same cycle with the spawn lists of `mobs` in place of those of the data, which
    /// it asks for at its first use after `mobs` has them.
    #[must_use]
    pub fn listed_by(&self, mobs: Arc<dyn NativeMobs>) -> Self {
        Self {
            data: Arc::clone(&self.data),
            listed: Some(listed::Listed::new(mobs)),
            blocks: Arc::clone(&self.blocks),
            physics: Arc::clone(&self.physics),
            natural: true,
        }
    }

    /// The category of a type that spawns by itself, by its name without `minecraft:`.
    #[must_use]
    pub fn category(&self, kind: &str) -> Option<Category> {
        self.data.kind(kind).map(|k| k.category)
    }

    /// The share of the cap that `chunks` spawnable chunks allow a category.
    #[must_use]
    pub fn cap(category: Category, chunks: usize) -> usize {
        category.max() * chunks / cycle::CHUNKS_OF_ONE_PLAYER
    }
}

impl Spawning for VanillaSpawning {
    fn structures(&self, opaque: &[u8]) -> ChunkBounds {
        structures::decode(opaque)
    }

    fn lists_for(&self, structure: &str) -> bool {
        self.structures().contains_key(structure)
    }

    fn cycle(&self, view: &dyn SpawnView, cycle: &Cycle<'_>) -> Vec<NewMob> {
        cycle::run(self, view, cycle)
    }

    fn idle_step(
        &self,
        view: &dyn SpawnView,
        kind: &str,
        category: Option<Category>,
        position: Vec3,
    ) -> u32 {
        // A monster in the light idles three times as fast.
        let monster = category.or_else(|| self.category(kind)) == Some(Category::Monster)
            && !matches!(
                kind,
                "slime" | "magma_cube" | "ghast" | "phantom" | "shulker"
            );
        let pos = <[f64; 3]>::from(position).map(|c| d2i(c.floor()));
        let (sky, block) = view.light(pos).unwrap_or((15, 0));
        let raw = sky.saturating_sub(view.sky_darken()).max(block);
        let ambient = self.data.light.dimension(view).ambient;
        if monster && light::magic_light(raw, ambient) > 0.5 {
            3
        } else {
            1
        }
    }

    fn spawner_allows(
        &self,
        view: &dyn SpawnView,
        cycle: &Cycle<'_>,
        kind: &str,
        feet: Vec3,
        custom: bool,
    ) -> bool {
        spawner::allows(self, view, cycle, kind, feet.into(), custom)
    }

    fn size(&self, kind: &str) -> Option<[f64; 2]> {
        self.data.kind(kind).map(|k| [k.width, k.height])
    }

    fn looks(
        &self,
        view: &dyn SpawnView,
        kind: &str,
        pos: BlockPos,
        roll: u64,
        group: &mut Group,
    ) -> Looks {
        self.new_looks(view, kind, pos.into(), roll, group)
    }

    fn monster(&self, kind: &str) -> bool {
        self.category(kind) == Some(Category::Monster)
    }

    fn generation(&self, view: &dyn SpawnView, cycle: &Cycle<'_>, chunk: ChunkPos) -> Vec<NewMob> {
        generation::run(self, view, cycle, chunk)
    }

    fn fate(&self, kind: &str, mob: &Watched) -> Fate {
        let found = match mob.category {
            Some(_) => self.data.any_kind(kind),
            None => self.data.kind(kind),
        };
        let Some(kind) = found else {
            return Fate::Stays;
        };
        // A plugin mob despawns by its own category, not by what it looks like.
        let (category, removable) = match mob.category {
            Some(category) => (category, !category.persistent()),
            None => (kind.category, kind.traits.removable(mob.age)),
        };
        let distance = f64::from(category.despawn_distance());
        let near = f64::from(NO_DESPAWN_DISTANCE);
        let at_once = mob.distance_sq > distance * distance;
        let by_chance =
            mob.idle > 600 && mob.roll.is_multiple_of(800) && mob.distance_sq > near * near;
        if removable && (at_once || by_chance) {
            Fate::Gone
        } else if mob.distance_sq < near * near {
            Fate::Near
        } else {
            Fate::Stays
        }
    }
}
