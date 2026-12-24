//! The contract registry: one `Arc<dyn Trait>` for each contract, with a
//! native or a WebAssembly provider behind it.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::plugin::contracts::dynamic::DynContract;
use crate::plugin::contracts::error::RegistryError;
use crate::plugin::contracts::value::HandleCheck;

/// What the generator knows about a contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractInfo {
    /// The ID, such as `test:greeter/api`.
    pub id: &'static str,
    /// The version of its WIT package.
    pub version: &'static str,
    /// One provider (`true`) or all providers (`false`).
    pub exclusive: bool,
    /// Marked `orewyn:contract engine`: the core defines it and a foundation implements it.
    pub engine: bool,
    /// Each function with whether it is routable: a parameter is a host
    /// handle that belongs to a world, so a call can go to the copy of that
    /// world. The generator marks it from the WIT.
    pub functions: &'static [(&'static str, bool)],
}

/// One registered provider.
#[derive(Clone)]
pub(crate) struct Provider {
    pub plugin: String,
    /// An `Arc<dyn Trait>`, boxed so it can be stored without its type.
    pub typed: Arc<dyn Any + Send + Sync>,
    pub dynamic: Arc<dyn DynContract>,
}

/// The registry. Callers look up a trait object and cannot tell a native
/// provider from a WebAssembly one.
pub struct Registry {
    pub(crate) handles: Arc<dyn HandleCheck>,
    providers: RwLock<BTreeMap<&'static str, Vec<Provider>>>,
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<&str> = self
            .providers
            .read()
            .map(|p| p.keys().copied().collect())
            .unwrap_or_default();
        f.debug_struct("Registry")
            .field("contracts", &ids)
            .finish_non_exhaustive()
    }
}

impl Registry {
    /// An empty registry that checks handles with `handles`.
    #[must_use]
    pub fn new(handles: Arc<dyn HandleCheck>) -> Self {
        Self {
            handles,
            providers: RwLock::new(BTreeMap::new()),
        }
    }

    /// The handle check that guards every call.
    pub(crate) fn handles(&self) -> Arc<dyn HandleCheck> {
        Arc::clone(&self.handles)
    }

    /// Adds a provider. For an exclusive contract a second provider is refused.
    ///
    /// # Errors
    ///
    /// Fails when an exclusive contract has a provider.
    pub(crate) fn insert(
        &self,
        info: &ContractInfo,
        plugin: &str,
        typed: Arc<dyn Any + Send + Sync>,
        dynamic: Arc<dyn DynContract>,
    ) -> Result<(), RegistryError> {
        let Ok(mut all) = self.providers.write() else {
            return Err(RegistryError::Unknown(info.id.to_owned()));
        };
        let list = all.entry(info.id).or_default();
        if let (true, Some(first)) = (info.exclusive, list.first()) {
            return Err(RegistryError::Exclusive {
                contract: info.id.to_owned(),
                first: first.plugin.clone(),
                second: plugin.to_owned(),
            });
        }
        list.push(Provider {
            plugin: plugin.to_owned(),
            typed,
            dynamic,
        });
        list.sort_by(|a, b| a.plugin.cmp(&b.plugin));
        Ok(())
    }

    /// Adds a provider of a contract that a plugin defines in its own WIT.
    /// The host has no trait for it, so only dynamic calls reach it. Such a
    /// contract has one provider.
    ///
    /// ponytail: the ID is leaked to fit the `&'static str` key of the
    /// registry; a plugin defines few contracts. Upgrade path: key by `String`.
    ///
    /// # Errors
    ///
    /// Fails when the contract already has a provider.
    pub fn insert_plugin_defined(
        &self,
        id: &str,
        plugin: &str,
        dynamic: Arc<dyn DynContract>,
    ) -> Result<(), RegistryError> {
        let known = self
            .providers
            .read()
            .ok()
            .and_then(|all| all.get_key_value(id).map(|(k, _)| *k));
        let id: &'static str = known.unwrap_or_else(|| Box::leak(id.to_owned().into_boxed_str()));
        let info = ContractInfo {
            id,
            version: "",
            exclusive: true,
            engine: false,
            functions: &[],
        };
        self.insert(&info, plugin, Arc::new(()), dynamic)
    }

    /// Removes every contract that `plugin` provides, such as when it is disabled.
    pub fn remove_plugin(&self, plugin: &str) {
        if let Ok(mut all) = self.providers.write() {
            for list in all.values_mut() {
                list.retain(|p| p.plugin != plugin);
            }
            all.retain(|_, l| !l.is_empty());
        }
    }

    /// The typed providers of a contract, in plugin-ID order.
    pub(crate) fn typed(&self, id: &str) -> Vec<Arc<dyn Any + Send + Sync>> {
        self.providers
            .read()
            .ok()
            .and_then(|all| {
                all.get(id)
                    .map(|l| l.iter().map(|p| Arc::clone(&p.typed)).collect())
            })
            .unwrap_or_default()
    }

    /// The first provider of a contract as a dynamic call, for a WebAssembly caller.
    #[must_use]
    pub fn dynamic(&self, id: &str) -> Option<Arc<dyn DynContract>> {
        self.providers
            .read()
            .ok()?
            .get(id)?
            .first()
            .map(|p| Arc::clone(&p.dynamic))
    }

    /// The plugin that provides the contract, the first one if several do.
    #[must_use]
    pub fn provider_of(&self, id: &str) -> Option<String> {
        self.providers
            .read()
            .ok()?
            .get(id)?
            .first()
            .map(|p| p.plugin.clone())
    }

    /// Whether any plugin provides the contract.
    #[must_use]
    pub fn provided(&self, id: &str) -> bool {
        self.dynamic(id).is_some()
    }
}
