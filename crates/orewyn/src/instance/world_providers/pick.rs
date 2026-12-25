//! The provider that a world names.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_shared::world::provider::WorldGenerator;

use super::WorldProviders;
use crate::plugin::host::WasmGenerator;

pub(super) fn pick<T: ?Sized>(
    map: &BTreeMap<String, Arc<T>>,
    world: &str,
    key: &str,
    id: &str,
) -> anyhow::Result<Arc<T>> {
    map.get(id).cloned().with_context(|| {
        format!("world `{world}` has `{key} = \"{id}\"`, but no plugin with that ID provides it")
    })
}

/// The generator that a world names: one linked into the server, or else a plugin, which the host
/// finds when it loads the plugins and refuses to start without.
pub(super) fn generator(
    p: &WorldProviders,
    wasm: &mut BTreeMap<String, Arc<WasmGenerator>>,
    id: &str,
) -> Arc<dyn WorldGenerator> {
    if let Some(g) = p.generators.get(id) {
        return Arc::clone(g);
    }
    let g = wasm
        .entry(id.to_owned())
        .or_insert_with(|| WasmGenerator::new(id, crate::storage::anvil::take_entities));
    let generator: Arc<dyn WorldGenerator> = Arc::<WasmGenerator>::clone(g);
    generator
}
