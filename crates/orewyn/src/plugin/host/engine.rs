//! The Wasmtime engine: pooled allocation, small stacks, an epoch clock.

use std::path::Path;
use std::sync::Arc;

use crate::plugin::MAX_MEMORY_MIB;
use crate::plugin::host::clock::Clock;
use wasmtime::{
    Cache, CacheConfig, Config, Engine, InstanceAllocationStrategy, PoolingAllocationConfig,
};

/// The share of one component. One that `cargo orewyn build` makes has 3 core instances,
/// 1 memory and 2 tables.
const CORE_INSTANCES: u32 = 8;
const MEMORIES: u32 = 2;
const TABLES: u32 = 4;

/// The engine, and the clock that advances its epoch.
pub struct HostEngine {
    engine: Engine,
    clock: Arc<Clock>,
    cache: Option<std::path::PathBuf>,
}

impl HostEngine {
    /// An engine with room for `copies` plugin copies at once.
    ///
    /// # Errors
    ///
    /// Fails if Wasmtime refuses the configuration.
    pub fn new(copies: usize, cache_dir: &Path) -> Result<Self, wasmtime::Error> {
        let mut config = Config::new();
        let cache = open_cache(&mut config, cache_dir);
        config
            .epoch_interruption(true)
            // Determinism: relaxed SIMD is off. NaN results are not made canonical, so their
            // bits are those of the processor
            // ([ADR i1570](../../../../docs/adr/i1570-nan-bits-are-the-processors.md)).
            .cranelift_nan_canonicalization(false)
            .wasm_relaxed_simd(false)
            .max_wasm_stack(256 * 1024);
        let n = u32::try_from(copies.saturating_mul(2).max(16)).unwrap_or(u32::MAX);
        let mut pool = PoolingAllocationConfig::new();
        // The pool has each share once for every copy, so no component takes the places of
        // another ([ADR i1415](../../../docs/adr/i1415-a-memory-limit-holds-for-the-whole-copy.md)).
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
        self.cache.as_deref()
    }

    /// The engine.
    #[must_use]
    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}

/// Turns on Wasmtime's own compilation cache in `dir`
/// ([ADR 0082](../../docs/adr/0082-the-precompiled-plugin-cache.md)). An empty
/// path, or a directory that cannot be written, leaves it off: the host
/// compiles every package at every start.
fn open_cache(config: &mut Config, dir: &Path) -> Option<std::path::PathBuf> {
    if dir.as_os_str().is_empty() {
        return None;
    }
    let probe = dir.join(".orewyn-write-test");
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&probe, b"orewyn")) {
        tracing::warn!(
            file.path = %dir.display(),
            exception.message = %e,
            "the plugin cache directory cannot be written; plugins compile at every start"
        );
        return None;
    }
    let _ = std::fs::remove_file(&probe);
    // Wasmtime takes only an absolute path, and the config's default is relative.
    let absolute = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut cc = CacheConfig::new();
    cc.with_directory(absolute);
    match Cache::new(cc) {
        Ok(cache) => {
            config.cache(Some(cache));
            Some(dir.to_path_buf())
        }
        Err(e) => {
            tracing::warn!(
                file.path = %dir.display(),
                exception.message = %format_args!("{e:#}"),
                "the plugin cache did not open; plugins compile at every start"
            );
            None
        }
    }
}
