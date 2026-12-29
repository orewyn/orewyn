//! The first-party providers that read tags, which a reload of the data packs reads again
//! ([ADR-2766](../../../docs/adr/ADR-2766-a-reload-replaces-the-providers-that-read-tags.md)).

use std::sync::Arc;

use orewyn_shared::world::behaviour::BlockBehaviour;
use orewyn_shared::world::mobs::NativeMobs;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::spawning::Spawning;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::instance::{first_party, spawning};
use crate::kernel::{Replaced, Reprovided};

/// The spawn cycle of the worlds that have the mobs of `mobs`, or vanilla's lists.
#[derive(Clone)]
pub(crate) struct Cycle {
    pub mobs: Option<Arc<dyn NativeMobs>>,
    pub spawning: Arc<dyn Spawning>,
}

/// Those in use. A provider that the caller of the instance gave is not among them.
#[derive(Clone, Default)]
pub(crate) struct Tagged {
    pub blocks: Option<Arc<dyn BlockBehaviour>>,
    pub physics: Option<Arc<dyn Physics>>,
    pub spawning: Vec<Cycle>,
}

impl Tagged {
    /// Reads them again with `tags`: the new ones, and what the kernel replaces with them.
    pub(crate) fn again(
        &self,
        config: &Config,
        blocks: &Arc<BlockRegistry>,
        biomes: &BiomeRegistry,
        tags: &orewyn_datapack::Tags,
    ) -> anyhow::Result<(Self, Reprovided)> {
        let mut next = Self::default();
        let mut replaced = Reprovided::default();
        if let Some(old) = &self.blocks {
            let new = first_party::behaviour(config, blocks, biomes, tags)?;
            next.blocks = Some(take(&mut replaced.blocks, old, new));
        }
        if let Some(old) = &self.physics {
            let new = first_party::vanilla_physics(config, blocks, tags)?;
            next.physics = Some(take(&mut replaced.physics, old, new));
        }
        // The spawn cycle asks the physics about the shapes of blocks.
        if let Some(physics) = next.physics.as_ref().filter(|_| !self.spawning.is_empty()) {
            let base = spawning::read(config, blocks, biomes, tags, Arc::clone(physics))?;
            let base = Arc::new(base);
            for old in &self.spawning {
                let new: Arc<dyn Spawning> = match &old.mobs {
                    Some(mobs) => Arc::new(base.listed_by(Arc::clone(mobs))),
                    None => Arc::<crate::vanilla::spawning::VanillaSpawning>::clone(&base),
                };
                next.spawning.push(Cycle {
                    mobs: old.mobs.clone(),
                    spawning: take(&mut replaced.spawning, &old.spawning, new),
                });
            }
        }
        Ok((next, replaced))
    }
}

/// Notes that `new` takes the place of `old`, and gives it back.
fn take<T: ?Sized>(all: &mut Vec<Replaced<T>>, old: &Arc<T>, new: Arc<T>) -> Arc<T> {
    all.push((Arc::clone(old), Arc::clone(&new)));
    new
}
