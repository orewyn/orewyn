//! The Wasmtime engine: pooled allocation, small stacks, a 1 ms epoch.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use loam_config::PluginLimits;
use wasmtime::{
    Cache, CacheConfig, Config, Engine, InstanceAllocationStrategy, PoolingAllocationConfig,
};

/// Time between epochs. Deadlines are counted in these.
pub const EPOCH: Duration = Duration::from_millis(1);

/// The engine, and the thread that advances its epoch.
pub struct HostEngine {
    engine: Engine,
    stop: Arc<AtomicBool>,
    ticks: Arc<AtomicU64>,
    ticker: Option<JoinHandle<()>>,
    cache: Option<std::path::PathBuf>,
}

impl HostEngine {
    /// An engine with room for `copies` plugin copies at once.
    ///
    /// # Errors
    ///
    /// Fails if Wasmtime refuses the configuration.
    pub fn new(
        limits: &PluginLimits,
        copies: usize,
        cache_dir: &Path,
    ) -> Result<Self, wasmtime::Error> {
        let mut config = Config::new();
        let cache = open_cache(&mut config, cache_dir);
        config
            .epoch_interruption(true)
            // Determinism: NaN results are canonical, and relaxed SIMD is off.
            .cranelift_nan_canonicalization(true)
            .wasm_relaxed_simd(false)
            .max_wasm_stack(256 * 1024);
        let n = u32::try_from(copies.saturating_mul(2).max(16)).unwrap_or(u32::MAX);
        let mut pool = PoolingAllocationConfig::new();
        pool.total_component_instances(n)
            .total_core_instances(n.saturating_mul(2))
            .total_memories(n.saturating_mul(2))
            .total_tables(n.saturating_mul(2))
            .max_memory_size((limits.memory_mib as usize) << 20);
        config.allocation_strategy(InstanceAllocationStrategy::Pooling(pool));
        let engine = Engine::new(&config)?;
        let stop = Arc::new(AtomicBool::new(false));
        let ticks = Arc::new(AtomicU64::new(0));
        let ticker = {
            let engine = engine.clone();
            let stop = Arc::clone(&stop);
            let ticks = Arc::clone(&ticks);
            loam_kernel::spawn_thread("loam-epoch", move || {
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(EPOCH);
                    engine.increment_epoch();
                    ticks.fetch_add(1, Ordering::Relaxed);
                }
            })
            .ok()
        };
        Ok(Self {
            engine,
            stop,
            ticks,
            ticker,
            cache,
        })
    }

    /// The epochs that have passed, counted next to the engine's own epoch.
    /// A call that waits for another copy moves its deadline by the epochs it waited.
    #[must_use]
    pub fn ticks(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.ticks)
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

impl Drop for HostEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.ticker.take() {
            let _ = t.join();
        }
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
    let probe = dir.join(".loam-write-test");
    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&probe, b"loam")) {
        tracing::warn!(dir = %dir.display(), "the plugin cache directory cannot be written ({e}); plugins compile at every start");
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
            tracing::warn!(dir = %dir.display(), "the plugin cache did not open ({e:#}); plugins compile at every start");
            None
        }
    }
}
