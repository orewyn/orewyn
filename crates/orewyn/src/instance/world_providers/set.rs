//! The set of providers that worlds name by plugin ID.

use crate::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::lighting::Lighting;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::provider::WorldGenerator;

/// World providers, by plugin ID. The server links the first-party ones;
/// a test adds its own.
#[derive(Clone, Default)]
pub struct WorldProviders {
    pub(crate) generators: BTreeMap<String, Arc<dyn WorldGenerator>>,
    pub(crate) storages: BTreeMap<String, Arc<dyn WorldStorage>>,
    pub(crate) lightings: BTreeMap<String, Arc<dyn Lighting>>,
    pub(crate) blocks: Vec<Arc<dyn orewyn_shared::world::behaviour::BlockBehaviour>>,
    pub(crate) physics: BTreeMap<String, Arc<dyn Physics>>,
}

impl WorldProviders {
    /// Adds a generator that worlds name in `generator`.
    #[must_use]
    pub fn generator(mut self, id: &str, g: Arc<dyn WorldGenerator>) -> Self {
        self.generators.insert(id.to_owned(), g);
        self
    }

    /// Adds a storage that worlds name in `storage`.
    #[must_use]
    pub fn storage(mut self, id: &str, s: Arc<dyn WorldStorage>) -> Self {
        self.storages.insert(id.to_owned(), s);
        self
    }

    /// Adds a provider of block behaviour. It is asked before `vanilla:blocks`.
    #[must_use]
    pub fn block_behaviour(
        mut self,
        b: Arc<dyn orewyn_shared::world::behaviour::BlockBehaviour>,
    ) -> Self {
        self.blocks.push(b);
        self
    }

    /// Adds a physics provider that worlds name in `physics`.
    #[must_use]
    pub fn physics(mut self, id: &str, p: Arc<dyn Physics>) -> Self {
        self.physics.insert(id.to_owned(), p);
        self
    }

    /// Adds a lighting provider that worlds name in `lighting`.
    #[must_use]
    pub fn lighting(mut self, id: &str, l: Arc<dyn Lighting>) -> Self {
        self.lightings.insert(id.to_owned(), l);
        self
    }
}
