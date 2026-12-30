//! A world generator that is a WebAssembly plugin: the typed [`WorldGenerator`] over the
//! `orewyn:world-gen/api` contract and the bytes of `orewyn_shared::world::codec`.
//!
//! One that provides `orewyn:world-gen/structures` too is searchable ([ADR-0558](../../docs/adr/ADR-0558-plugin-generators-answer-searches.md)).
//! The server makes one for each world whose `generator` is a plugin ID. The plugins load after
//! that, so it is bound to the contract registry later; a call before then is an error.
//!
//! Pool jobs that generate at the same time get a spare copy each
//! ([ADR-0201](../../docs/adr/ADR-0201-a-generator-copy-for-each-worker.md)). A call that no spare
//! may answer finds the contract busy; the bridge waits and tries again.
//!
//! `ponytail:` a generator with state hooks keeps one copy, so it makes one chunk at a time.
//! Upgrade path: restore its last save into each spare.

use orewyn_model::clock::sleep_blocking;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::kernel::SharedHandles;
use crate::plugin::contracts::generated::orewyn_world_gen_api as world_gen_api;
use crate::plugin::contracts::generated::orewyn_world_gen_biomes as biomes_api;
use crate::plugin::contracts::generated::orewyn_world_gen_structures as structures_api;
use crate::plugin::contracts::generated::orewyn_world_gen_tiles as tiles_api;
use crate::plugin::contracts::{ContractError, Handle, Registry};
use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator, check_dimension};

use crate::plugin::host::BootError;
use biomes_api::WorldGenBiomes;
use structures_api::WorldGenStructures;
use tiles_api::WorldGenTiles;
use world_gen_api::WorldGenApi;

mod binding;
mod generator;
mod searches;

pub(crate) use binding::{bind_all, prepare_worlds};

const TRIES: u32 = 20_000;
const PAUSE: Duration = Duration::from_micros(250);

struct Bound {
    api: Arc<dyn WorldGenApi>,
    handles: SharedHandles,
    structures: Option<Arc<dyn WorldGenStructures>>,
    biomes: Option<Arc<dyn WorldGenBiomes>>,
    tiles: Option<Arc<dyn WorldGenTiles>>,
}

/// Moves the entities of a generated chunk out of its opaque part.
pub type TakeEntities = fn(&mut Chunk);

/// A generator by a plugin of the instance.
pub struct WasmGenerator {
    plugin: String,
    bound: OnceLock<Bound>,
    /// The worlds that name this generator.
    worlds: Mutex<Vec<Served>>,
    take_entities: TakeEntities,
}

/// A world of a generator.
struct Served {
    ctx: WorldCtx,
    dimension_type: String,
    needs_spawn: bool, // neither the config nor storage gives the spawn point
}

impl WasmGenerator {
    /// A generator that is provided by `plugin`, once the plugins have loaded.
    #[must_use]
    pub fn new(plugin: &str, take_entities: TakeEntities) -> Arc<Self> {
        Arc::new(Self {
            plugin: plugin.to_owned(),
            bound: OnceLock::new(),
            worlds: Mutex::default(),
            take_entities,
        })
    }

    /// The ID of the plugin.
    #[must_use]
    pub fn plugin(&self) -> &str {
        &self.plugin
    }

    /// Records a world that uses the generator, to check its dimension type once it is bound.
    pub fn serves(&self, world: &WorldCtx, dimension_type: &str, needs_spawn: bool) {
        self.worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Served {
                ctx: world.clone(),
                dimension_type: dimension_type.to_owned(),
                needs_spawn,
            });
    }

    /// Binds the generator to the provider in the registry.
    ///
    /// # Errors
    ///
    /// When the plugin is not the provider of `orewyn:world-gen/api`.
    pub(crate) fn bind(
        &self,
        registry: &Registry,
        handles: &SharedHandles,
    ) -> Result<(), BootError> {
        let provider = registry.provider_of(world_gen_api::INFO.id);
        let api =
            world_gen_api::get(registry).filter(|_| provider.as_deref() == Some(&self.plugin));
        let Some(api) = api else {
            return Err(BootError::Kernel(format!(
                "a world names the generator `{}`, but no plugin with that ID provides `{}`{}",
                self.plugin,
                world_gen_api::INFO.id,
                provider.map_or_else(String::new, |p| format!(" (`{p}` does)")),
            )));
        };
        let ours = |id| registry.provider_of(id).as_deref() == Some(&self.plugin);
        let _ = self.bound.set(Bound {
            api,
            handles: handles.clone(),
            structures: structures_api::get(registry).filter(|_| ours(structures_api::INFO.id)),
            biomes: biomes_api::get(registry).filter(|_| ours(biomes_api::INFO.id)),
            tiles: tiles_api::get(registry).filter(|_| ours(tiles_api::INFO.id)),
        });
        let worlds = self
            .worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for served in worlds.iter() {
            check_dimension(self, &self.plugin, &served.ctx, &served.dimension_type)
                .map_err(BootError::Kernel)?;
        }
        Ok(())
    }

    /// Each world that needs its spawn point from the generator, with what it answers now.
    fn spawns(&self) -> Vec<binding::WorldSpawn> {
        let worlds = self
            .worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        worlds
            .iter()
            .filter(|served| served.needs_spawn)
            .map(|served| {
                let at = self.spawn(&served.ctx).map(|p| (p.x, p.y, p.z));
                (served.ctx.world.clone(), at)
            })
            .collect()
    }

    fn call<T>(
        &self,
        world: &WorldCtx,
        f: impl Fn(&dyn WorldGenApi, Handle) -> Result<T, ContractError>,
    ) -> Result<T, String> {
        let b = self
            .bound
            .get()
            .ok_or_else(|| format!("the generator `{}` has not loaded yet", self.plugin))?;
        let handle = b.handles.ensure_world(&world.world);
        for _ in 0..TRIES {
            match f(b.api.as_ref(), handle) {
                Err(ContractError::Busy(_)) => sleep_blocking(PAUSE),
                other => return other.map_err(|e| e.to_string()),
            }
        }
        Err(format!("the generator `{}` stayed busy", self.plugin))
    }
}
