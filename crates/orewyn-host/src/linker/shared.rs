//! What is made once for all plugins of a package: the list of its imports and their linking.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use wasmtime::Engine;
use wasmtime::component::{Component, InstancePre};

use super::check::{self, Import};
use crate::plugin::Manifest;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api;

type Linked = Result<InstancePre<Ctx>, String>;

/// What is known of one component.
#[derive(Default)]
struct Entry {
    imports: OnceLock<Result<Vec<Import>, String>>,
    linked: OnceLock<Linked>,
}

/// The components that are linked, by where their code is. Each use is for one registry, one
/// set of worlds and one set of services, which is what the imports answer from.
#[derive(Default)]
pub(crate) struct Links(Mutex<BTreeMap<usize, Arc<Entry>>>);

impl Links {
    /// The imports of `component`, checked against `manifest` and linked. `link` makes the
    /// linking for the first plugin that asks. The imports of the database answer from the
    /// queue of one plugin, so a component that has them is linked for each plugin.
    ///
    /// # Errors
    ///
    /// A reason that names the import that the plugin may not use or that did not link.
    pub(crate) fn of(
        &self,
        engine: &Engine,
        component: &Component,
        manifest: &Manifest,
        link: impl FnOnce() -> Linked,
    ) -> Linked {
        let entry = {
            let mut links = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            // What `linked` holds keeps the code, so no other component has its address
            // meanwhile.
            let code = component.image_range().start as usize;
            Arc::clone(links.entry(code).or_default())
        };
        let imports = entry
            .imports
            .get_or_init(|| check::imports(engine, component))
            .as_ref()
            .map_err(Clone::clone)?;
        check::allowed(imports, manifest)?;
        if imports.iter().any(|i| i.contract() == host_api::DATABASE) {
            return link();
        }
        entry.linked.get_or_init(link).clone()
    }
}
