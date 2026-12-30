//! The Wasmtime engine: pooled allocation, small stacks, an epoch clock.

use orewyn_model::clock::SharedClock;
use std::path::Path;
use std::sync::Arc;

use crate::plugin::MAX_MEMORY_MIB;
use crate::plugin::host::cache;
use crate::plugin::host::clock::Clock;
use wasmtime::{Cache, Config, Engine, InstanceAllocationStrategy, PoolingAllocationConfig};

/// The share of one component. One that `cargo orewyn build` makes has 3 core instances,
/// 1 memory and 2 tables.
const CORE_INSTANCES: u32 = 8;
const MEMORIES: u32 = 2;
const TABLES: u32 = 4;

/// The engine, and the clock that advances its epoch.
pub struct HostEngine {
    engine: Engine,
    clock: Arc<Clock>,
    /// The time of the instance.
    pub(crate) time: SharedClock,
    cache: Option<(std::path::PathBuf, Cache)>,
}

impl HostEngine {
    /// An engine with room for `copies` plugin copies at once.
    ///
    /// # Errors
    ///
    /// Fails if Wasmtime refuses the configuration.
    pub fn new(copies: usize, cache_dir: &Path) -> Result<Self, wasmtime::Error> {
        let mut config = Config::new();
        let cache = cache::open(&mut config, cache_dir);
        config
            .epoch_interruption(true)
            // Determinism: relaxed SIMD is off. NaN results are not made canonical, so their
            // bits are those of the processor
            // ([ADR-0570](../../../../docs/adr/ADR-0570-nan-bits-are-the-processors.md)).
            .cranelift_nan_canonicalization(false)
            .wasm_relaxed_simd(false)
            .max_wasm_stack(256 * 1024);
        let n = u32::try_from(copies.saturating_mul(2).max(16)).unwrap_or(u32::MAX);
        let mut pool = PoolingAllocationConfig::new();
        // The pool has each share once for every copy, so no component takes the places of
        // another ([ADR-0526](../../../docs/adr/ADR-0526-a-memory-limit-holds-for-the-whole-copy.md)).
        pool.total_component_instances(n)
            .max_core_instances_per_component(CORE_INSTANCES)
            .total_core_instances(n.saturating_mul(CORE_INSTANCES))
            .max_memories_per_component(MEMORIES)
            .total_memories(n.saturating_mul(MEMORIES))
            .max_tables_per_component(TABLES)
            .total_tables(n.saturating_mul(TABLES))
            // The most that any copy can have. Each store sets its own limit, and a
            // reload can bring a plugin with a higher one.
            .max_memory_size((MAX_MEMORY_MIB as usize) << 20);
        config.allocation_strategy(InstanceAllocationStrategy::Pooling(pool));
        let engine = Engine::new(&config)?;
        let clock = Arc::new(Clock::start(engine.clone())?);
        Ok(Self {
            engine,
            clock,
            time: SharedClock::default(),
            cache,
        })
    }

    /// The clock that the deadlines of calls count in.
    #[must_use]
    pub fn clock(&self) -> Arc<Clock> {
        Arc::clone(&self.clock)
    }

    /// The directory of the compilation cache, if there is one.
    #[must_use]
    pub fn cache_dir(&self) -> Option<&Path> {
        self.cache.as_ref().map(|(dir, _)| dir.as_path())
    }

    /// How many components came from the compilation cache until now.
    pub(crate) fn cache_hits(&self) -> usize {
        self.cache
            .as_ref()
            .map_or(0, |(_, cache)| cache.cache_hits())
    }

    /// How many components the cache gave back or took in until now.
    pub(crate) fn cache_answers(&self) -> usize {
        self.cache
            .as_ref()
            .map_or(0, |(_, cache)| cache.cache_hits() + cache.cache_misses())
    }

    /// The engine.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}
