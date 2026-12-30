//! The code of the packages that the enabled plugins come in.

use std::collections::{BTreeMap, BTreeSet};

use wasmtime::component::Component;

use crate::plugin::Resolved;
use crate::plugin::host::compile::{self, Built};
use crate::plugin::host::compile_threads::Urgency;
use crate::plugin::host::discover::Package;
use crate::plugin::host::engine::HostEngine;

use super::{Origin, Sources};

/// The code of each package of the enabled plugins, by package number.
pub(super) fn components(
    graph: &Resolved,
    src: &Sources<'_>,
    engine: &HostEngine,
) -> BTreeMap<usize, Result<Component, String>> {
    let mut built = compile_enabled(graph, src, engine);
    let mut components = BTreeMap::new();
    for id in &graph.enabled {
        if let Some(Origin::Wasm(n)) = src.origins.get(id) {
            components
                .entry(*n)
                .or_insert_with(|| take(&mut built, *n, engine, src.packages));
        }
    }
    components
}

/// Compiles the packages of the enabled plugins, all at the same time, by package number.
fn compile_enabled(
    graph: &Resolved,
    src: &Sources<'_>,
    engine: &HostEngine,
) -> BTreeMap<usize, Result<Built, String>> {
    let wanted: BTreeSet<usize> = graph
        .enabled
        .iter()
        .filter_map(|id| match src.origins.get(id) {
            Some(Origin::Wasm(n)) => Some(*n),
            _ => None,
        })
        .collect();
    let (numbers, packages): (Vec<usize>, Vec<&Package>) = wanted
        .iter()
        .filter_map(|n| src.packages.get(*n).map(|p| (*n, p)))
        .unzip();
    match compile::all(engine, &packages, Urgency::Start) {
        Ok(built) => numbers.into_iter().zip(built.into_iter().map(Ok)).collect(),
        Err(why) => numbers.into_iter().map(|n| (n, Err(why.clone()))).collect(),
    }
}

/// The code of package `n`, taken from what was compiled and logged at its first use.
fn take(
    built: &mut BTreeMap<usize, Result<Built, String>>,
    n: usize,
    engine: &HostEngine,
    packages: &[Package],
) -> Result<Component, String> {
    let (Some(b), Some(package)) = (built.remove(&n), packages.get(n)) else {
        return Err("its package is gone".to_owned());
    };
    let b = b?;
    b.log(engine, &package.file);
    b.component
}
