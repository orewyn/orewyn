//! Registers the contracts of a started plugin, and keeps what a reload needs to do it again.

use std::sync::{Arc, Mutex};

use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use crate::plugin::contracts::generated::{CONTRACTS, provide_dynamic};

use crate::plugin::host::cell::Cell;
use crate::plugin::host::provider::WasmProvider;
use crate::plugin::host::traps::Traps;

/// Registers each contract that the plugin provides.
pub(super) fn provide_all(
    manifest: &Manifest,
    registry: &Arc<Registry>,
    from: &Provider,
) -> Result<(), String> {
    for contract in manifest.provides.keys() {
        let known = CONTRACTS.iter().find(|c| c.id == contract);
        // A contract that the plugin defines in its own WIT has the version of the manifest.
        let version = known.map_or_else(
            || {
                manifest
                    .provides
                    .get(contract)
                    .map_or_else(String::new, ToString::to_string)
            },
            |c| c.version.to_owned(),
        );
        let provider: Arc<dyn crate::plugin::contracts::DynContract> = Arc::new(WasmProvider {
            cell: Arc::clone(&from.cell),
            spares: Arc::clone(
                &from
                    .cell
                    .lock()
                    .map_err(|_| "the plugin lock is poisoned".to_owned())?
                    .spares,
            ),
            contract: contract.clone(),
            version,
        });
        let plugin = manifest.id.to_string();
        if known.is_some() {
            provide_dynamic(registry, contract, &plugin, provider)
        } else {
            registry.insert_plugin_defined(contract, &plugin, provider)
        }
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// What a reload needs to register the contracts of a plugin again.
#[derive(Clone)]
pub(crate) struct Provider {
    pub(crate) cell: Arc<Mutex<Cell>>,
    /// Outside the lock, for the code that a reload brings.
    pub(crate) traps: Arc<Traps>,
}

impl Provider {
    /// Registers the contracts of `manifest`, after removing those of its plugin. A failure
    /// is logged: the reload that calls this can no longer be undone.
    pub(crate) fn register(&self, manifest: &Manifest, registry: &Arc<Registry>) {
        registry.remove_plugin(&manifest.id.to_string());
        if let Err(e) = provide_all(manifest, registry, self) {
            tracing::error!(
                plugin.id = %manifest.id,
                exception.message = %e,
                "the contracts of a plugin did not register"
            );
        }
    }
}
