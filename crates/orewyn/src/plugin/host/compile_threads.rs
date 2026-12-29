//! The threads that compile packages
//! ([ADR-2780](../../../../../docs/adr/ADR-2780-packages-compile-on-a-pool-of-their-own.md)).
//! Wasmtime compiles the functions of a component on the pool that calls it.

use std::thread::available_parallelism;

/// Who waits for a compile.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Urgency {
    /// The instance is starting and nobody plays: every core.
    Start,
    /// Players are online: half of the cores, so that the tick keeps the others.
    Reload,
}

impl Urgency {
    fn threads(self, cores: usize) -> usize {
        match self {
            Self::Start => cores.max(1),
            Self::Reload => (cores / 2).max(1),
        }
    }
}

/// Runs `work` on a pool that lives as long as the call.
///
/// # Errors
///
/// The system gives no thread.
pub(crate) fn run<T: Send>(urgency: Urgency, work: impl FnOnce() -> T + Send) -> Result<T, String> {
    let cores = available_parallelism().map_or(1, std::num::NonZero::get);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(urgency.threads(cores))
        .thread_name(|i| format!("orewyn-compile-{i}"))
        .build()
        .map_err(|e| format!("no thread to compile on: {e}"))?;
    Ok(pool.install(work))
}

#[cfg(test)]
mod tests;
