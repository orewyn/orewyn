//! Compiles packages, several at the same time, through the cache when there is one, and says
//! of each where its code came from
//! ([ADR-2995](../../../docs/adr/ADR-2995-packages-compile-at-the-same-time.md)).

use orewyn_model::clock::{Clock as _, SystemClock};
use std::time::Duration;

use rayon::prelude::*;
use wasmtime::component::Component;

use crate::plugin::host::compile_threads::{self, Urgency};
use crate::plugin::host::discover::Package;
use crate::plugin::host::engine::HostEngine;
use crate::plugin::host::seen::Seen;

/// One package, compiled or not.
pub(crate) struct Built {
    /// The code, or why there is none.
    pub(crate) component: Result<Component, String>,
    took: Duration,
    from_cache: bool,
}

impl Built {
    /// Says that the code was not compiled.
    pub(crate) fn found_in_cache(&mut self) {
        self.from_cache = true;
    }

    /// Logs where the code of the package `file` came from. Nothing when there is none: who
    /// needs the package logs the reason.
    pub(crate) fn log(&self, engine: &HostEngine, file: &str) {
        if self.component.is_err() {
            return;
        }
        let took = self.took.as_secs_f64();
        match engine.cache_dir() {
            Some(dir) if self.from_cache => tracing::info!(
                plugin.package = %file,
                file.path = %dir.display(),
                minecraft.operation.duration = took,
                "package loaded from the cache, nothing compiled"
            ),
            Some(dir) => tracing::info!(
                plugin.package = %file,
                file.path = %dir.display(),
                minecraft.operation.duration = took,
                "package compiled and cached"
            ),
            None => tracing::info!(
                plugin.package = %file,
                minecraft.operation.duration = took,
                "package compiled"
            ),
        }
    }
}

/// Compiles every package of `packages` and gives them back in the same order.
///
/// # Errors
///
/// The system gives no thread.
pub(crate) fn all(
    engine: &HostEngine,
    packages: &[&Package],
    urgency: Urgency,
) -> Result<Vec<Built>, String> {
    let seen = Seen::before(engine, packages);
    let built = compile_threads::run(urgency, || {
        packages.par_iter().map(|p| one(engine, p)).collect()
    })?;
    Ok(seen.after(engine, built))
}

fn one(engine: &HostEngine, pkg: &Package) -> Built {
    let started = SystemClock.now();
    let component =
        Component::new(engine.engine(), &pkg.bytes).map_err(|e| format!("{}: {e:#}", pkg.file));
    Built {
        component,
        took: SystemClock.since(started),
        from_cache: false,
    }
}
