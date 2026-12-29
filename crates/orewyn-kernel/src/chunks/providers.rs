//! Who answers for a world's chunks, blocks and physics.

use crate::model::world_storage::WorldStorage;
use std::sync::Arc;

use crate::model::lighting::Lighting;
use orewyn_shared::world::behaviour::BlockBehaviour;
use orewyn_shared::world::mobs::NativeMobs;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::provider::WorldGenerator;
use orewyn_shared::world::spawning::Spawning;

/// The three providers of a world. A missing one has the defaults of the world config: a void
/// world, chunks kept in memory, full sky light.
#[derive(Clone, Default)]
pub struct Providers {
    /// `orewyn:world-gen/api`.
    pub generator: Option<Arc<dyn WorldGenerator>>,
    /// The built-in storage of the world.
    pub storage: Option<Arc<dyn WorldStorage>>,
    /// The lighting of the world.
    pub lighting: Option<Arc<dyn Lighting>>,
    /// The providers of `orewyn:block-behaviour/api`, routed by block: the first that claims a
    /// block answers for it.
    pub blocks: Vec<Arc<dyn BlockBehaviour>>,
    /// `orewyn:physics/api`, for what moves by itself: without it no block falls.
    pub physics: Option<Arc<dyn Physics>>,
    /// What spawns and despawns by itself.
    pub spawning: Option<Arc<dyn Spawning>>,
    /// The vanilla mobs that act.
    pub mobs: Option<Arc<dyn NativeMobs>>,
}

/// Each provider that a reload of the data packs read again, after the one that it replaces
/// ([ADR-2766](../../../docs/adr/ADR-2766-a-reload-replaces-the-providers-that-read-tags.md)).
#[derive(Default)]
pub struct Reprovided {
    /// The block behaviour.
    pub blocks: Vec<Replaced<dyn BlockBehaviour>>,
    /// The physics.
    pub physics: Vec<Replaced<dyn Physics>>,
    /// The spawn cycles.
    pub spawning: Vec<Replaced<dyn Spawning>>,
}

/// The provider that leaves and the one that takes its place.
pub type Replaced<T> = (Arc<T>, Arc<T>);

/// Puts the new provider in `held`, if `held` is one that leaves.
pub(crate) fn replace<T: ?Sized>(held: &mut Arc<T>, all: &[Replaced<T>]) {
    let old = Arc::as_ptr(held);
    let found = all
        .iter()
        .find(|(o, _)| std::ptr::addr_eq(Arc::as_ptr(o), old));
    if let Some((_, new)) = found {
        *held = Arc::clone(new);
    }
}

impl Reprovided {
    /// Takes the new providers into those of one world.
    pub(crate) fn take(&self, held: &mut Providers) {
        for blocks in &mut held.blocks {
            replace(blocks, &self.blocks);
        }
        if let Some(physics) = &mut held.physics {
            replace(physics, &self.physics);
        }
        if let Some(spawning) = &mut held.spawning {
            replace(spawning, &self.spawning);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Arc, replace};

    #[test]
    fn only_a_provider_that_leaves_is_replaced() {
        let (old, new, other) = (Arc::new(1), Arc::new(2), Arc::new(1));
        let all = [(Arc::clone(&old), new)];
        let (mut held, mut kept) = (old, Arc::clone(&other));
        replace(&mut held, &all);
        replace(&mut kept, &all);
        assert_eq!(*held, 2);
        assert!(Arc::ptr_eq(&kept, &other));
    }
}
