//! Registers the contracts of a started plugin, and keeps what a reload needs to do it again.

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use crate::kernel::{ScopeContext, Worlds};
use crate::plugin::Manifest;
use crate::plugin::contracts::Registry;
use crate::plugin::contracts::generated::{CONTRACTS, provide_dynamic};

use crate::plugin::host::cell::{Cell, Routes};
use crate::plugin::host::copy::Shared;
use crate::plugin::host::provider::WasmProvider;
use crate::plugin::host::routed::RoutedProvider;

/// A world asks its generator while it loads, before the world has a copy of any plugin.
/// So a world-scope or region-scope generator answers from a copy of its own, at instance
/// scope, which gets no events or ticks ([ADR 0351](../../../../docs/adr/0351-a-generator-at-world-scope-has-its-own-copy.md)).
const OWN_COPY: &str = "orewyn:world-gen/api";
/// Answered by the same copy, as it answers for the same worlds.
const ALSO_OWN: &str = "orewyn:world-gen/structures";

/// The copy behind [`OWN_COPY`], if `manifest` needs one at this scope.
pub(super) fn own_copy(
    shared: &Arc<Shared>,
    manifest: &Manifest,
    scope: crate::plugin::Scope,
) -> Result<Option<Cell>, String> {
    if scope == crate::plugin::Scope::Instance || !manifest.provides.contains_key(OWN_COPY) {
        return Ok(None);
    }
    let traps = Arc::new(AtomicU32::new(0));
    Cell::new(Arc::clone(shared), traps, ScopeContext::instance()).map(Some)
}

/// Registers each contract that the plugin provides: a provider that calls the
/// one instance, or one that routes by handle to the copies.
pub(super) fn provide_all(
    manifest: &Manifest,
    registry: &Arc<Registry>,
    worlds: &Arc<Worlds>,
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
        let own = from
            .own
            .as_ref()
            .filter(|_| contract == OWN_COPY || contract == ALSO_OWN);
        let provider: Arc<dyn crate::plugin::contracts::DynContract> =
            match from.cell.as_ref().or(own) {
                Some(cell) => Arc::new(WasmProvider {
                    cell: Arc::clone(cell),
                    spares: Arc::clone(
                        &cell
                            .lock()
                            .map_err(|_| "the plugin lock is poisoned".to_owned())?
                            .spares,
                    ),
                    contract: contract.clone(),
                    version,
                }),
                None => Arc::new(RoutedProvider {
                    region: from.scope == crate::plugin::Scope::Region,
                    routes: Arc::clone(&from.routes),
                    worlds: Arc::clone(worlds),
                    contract: contract.clone(),
                    version,
                }),
            };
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
    pub(crate) cell: Option<Arc<Mutex<Cell>>>,
    pub(crate) routes: Arc<Routes>,
    pub(crate) scope: crate::plugin::Scope,
    /// The generator's own copy. It keeps its place across reloads, because the worlds hold
    /// on to it.
    pub(crate) own: Option<Arc<Mutex<Cell>>>,
    /// The code of a reload, which takes the place of `own` when the set is committed.
    pub(crate) next_own: Option<Arc<Mutex<Option<Cell>>>>,
}

impl Provider {
    /// What a reload of the plugin keeps, with a new generator copy of `shared`.
    pub(crate) fn reloaded(
        mut self,
        shared: &Arc<Shared>,
        manifest: &Manifest,
    ) -> Result<Self, String> {
        let next = own_copy(shared, manifest, self.scope)?;
        if next.is_some() && self.own.is_none() {
            return Err(format!(
                "{} starts to provide `{OWN_COPY}`; restart the instance",
                manifest.id
            ));
        }
        self.next_own = next.map(|c| Arc::new(Mutex::new(Some(c))));
        Ok(self)
    }

    /// Registers the contracts of `manifest`, after removing those of its plugin. A failure
    /// is logged: the reload that calls this can no longer be undone.
    pub(crate) fn register(
        &self,
        manifest: &Manifest,
        registry: &Arc<Registry>,
        worlds: &Arc<Worlds>,
    ) {
        if let Err(e) = self.try_register(manifest, registry, worlds) {
            tracing::error!(
                plugin.id = %manifest.id,
                exception.message = %e,
                "the contracts of a plugin did not register"
            );
        }
    }

    fn try_register(
        &self,
        manifest: &Manifest,
        registry: &Arc<Registry>,
        worlds: &Arc<Worlds>,
    ) -> Result<(), String> {
        registry.remove_plugin(&manifest.id.to_string());
        let next = self.next_own.as_ref().and_then(|n| n.lock().ok()?.take());
        if let (Some(next), Some(own)) = (next, &self.own) {
            own.lock()
                .map_err(|_| "the generator's copy is poisoned")?
                .replace(next);
        }
        provide_all(manifest, registry, worlds, self)
    }
}
