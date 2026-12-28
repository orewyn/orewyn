//! Defines components in the store and logs the ones it refuses.

use crate::kernel::store::Store;
use orewyn_contracts::{Manifest, PluginId};

/// Defines one component of a plugin, or of the host when there is no plugin.
pub(crate) fn define(store: &mut Store, name: &str, size: usize, plugin: Option<&PluginId>) {
    if let Err(e) = store.define(name, size) {
        tracing::error!(
            plugin.id = plugin.map(tracing::field::display),
            minecraft.entity.component = %name,
            exception.message = %e,
            "a component was not defined"
        );
    }
}

/// Defines the components of a manifest.
pub(crate) fn define_all(store: &mut Store, manifest: &Manifest) {
    for (name, def) in &manifest.components {
        define(store, name, def.size as usize, Some(&manifest.id));
    }
}
