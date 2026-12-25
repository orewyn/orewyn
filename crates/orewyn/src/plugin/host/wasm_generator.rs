//! A world generator that is a WebAssembly plugin: the typed [`WorldGenerator`] over the
//! `orewyn:world-gen/api` contract and the bytes of `orewyn_shared::world::codec`.
//!
//! The server makes one for each world whose `generator` is a plugin ID. The plugins load after
//! that, so it is bound to the contract registry later; a call before then is an error.
//!
//! Pool jobs that generate at the same time get a spare copy each
//! ([ADR 0400](../../docs/adr/0400-a-generator-copy-for-each-worker.md)). A call that no spare
//! may answer finds the contract busy; the bridge waits and tries again.
//!
//! `ponytail:` a generator with state hooks keeps one copy, so it makes one chunk at a time.
//! Upgrade path: restore its last save into each spare.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::kernel::SharedHandles;
use crate::plugin::contracts::generated::orewyn_world_gen_api as world_gen_api;
use crate::plugin::contracts::{ContractError, Handle, Registry};
use orewyn_shared::world::codec::{
    Neighbour, decode_chunk, decode_spawn, encode_chunk, encode_neighbours,
};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator, check_dimension};
use orewyn_shared::world::{Chunk, Status, StatusPlan};

use crate::plugin::host::BootError;
use world_gen_api::WorldGenApi;

/// How often a busy call is tried again, and how long to wait between tries.
const TRIES: u32 = 20_000;
const PAUSE: Duration = Duration::from_micros(250);

struct Bound {
    api: Arc<dyn WorldGenApi>,
    handles: SharedHandles,
}

/// A generator by a plugin of the instance.
pub struct WasmGenerator {
    plugin: String,
    bound: OnceLock<Bound>,
    /// The worlds that name this generator, with their dimension types.
    worlds: Mutex<Vec<(WorldCtx, String)>>,
}

impl WasmGenerator {
    /// A generator that is provided by `plugin`, once the plugins have loaded.
    #[must_use]
    pub fn new(plugin: &str) -> Arc<Self> {
        Arc::new(Self {
            plugin: plugin.to_owned(),
            bound: OnceLock::new(),
            worlds: Mutex::default(),
        })
    }

    /// The ID of the plugin.
    #[must_use]
    pub fn plugin(&self) -> &str {
        &self.plugin
    }

    /// Records a world that uses the generator, to check its dimension type once it is bound.
    pub fn serves(&self, world: &WorldCtx, dimension_type: &str) {
        self.worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((world.clone(), dimension_type.to_owned()));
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
        let _ = self.bound.set(Bound {
            api,
            handles: handles.clone(),
        });
        let worlds = self
            .worlds
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for (world, dimension_type) in worlds.iter() {
            check_dimension(self, &self.plugin, world, dimension_type)
                .map_err(BootError::Kernel)?;
        }
        Ok(())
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
                Err(ContractError::Busy(_)) => std::thread::sleep(PAUSE),
                other => return other.map_err(|e| e.to_string()),
            }
        }
        Err(format!("the generator `{}` stayed busy", self.plugin))
    }
}

/// Binds each generator to its plugin.
///
/// # Errors
///
/// When a plugin is not the provider that a world names.
pub(crate) fn bind_all(
    generators: &[Arc<WasmGenerator>],
    registry: &Registry,
    handles: &SharedHandles,
) -> Result<(), BootError> {
    generators
        .iter()
        .try_for_each(|g| g.bind(registry, handles))
}

impl WorldGenerator for WasmGenerator {
    fn plan(&self, world: &WorldCtx) -> StatusPlan {
        self.call(world, |api, h| api.statuses(h))
            .and_then(|b| StatusPlan::decode(&b).map_err(|e| e.to_string()))
            .unwrap_or_else(|e| {
                tracing::error!(
                    plugin.id = %self.plugin,
                    exception.message = %e,
                    "the generator gave no plan"
                );
                StatusPlan::single(Status::Empty)
            })
    }

    fn generate(
        &self,
        world: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let bytes = encode_chunk(&chunk);
        let near: Vec<Neighbour> = neighbours
            .iter()
            .map(|n| Neighbour {
                dx: n.dx,
                dz: n.dz,
                chunk: encode_chunk(n.chunk),
            })
            .collect();
        let near = encode_neighbours(&near);
        let out = self.call(world, |api, h| {
            api.generate(h, world.seed, bytes.clone(), status as u8, near.clone())
        })?;
        decode_chunk(&out).map_err(|e| e.to_string())
    }

    fn spawn(&self, world: &WorldCtx) -> Option<(i32, i32, i32)> {
        let bytes = self.call(world, |api, h| api.spawn(h, world.seed)).ok()?;
        decode_spawn(&bytes).ok().flatten()
    }

    fn dimension_types(&self, world: &WorldCtx) -> Result<Vec<String>, String> {
        let types = self.call(world, |api, h| api.dimension_types(h))?;
        Ok(types.lines().map(str::to_owned).collect())
    }
}
