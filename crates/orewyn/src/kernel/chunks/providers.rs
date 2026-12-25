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
