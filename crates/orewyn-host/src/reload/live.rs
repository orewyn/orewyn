//! What the watcher knows about the plugins that run now.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::config::PluginSettings;
use crate::kernel::reload::ReloadPlan;
use crate::plugin::{Manifest, PluginId, Resolved};

use crate::plugin::host::discover::Package;
use crate::plugin::host::start::Provider;

/// The plugins that run, as the last successful start or reload left them.
pub(crate) struct Live {
    /// The plugin settings in force.
    pub(crate) settings: PluginSettings,
    /// Every manifest: those of packages and those of native plugins.
    pub(crate) manifests: Vec<Arc<Manifest>>,
    /// The packages of the plugin directory, by file name.
    pub(crate) files: BTreeMap<String, Package>,
    /// The text of the config file that these settings came from.
    pub(crate) config_text: Option<String>,
    /// The plugins that are native plugins. They never reload.
    pub(crate) natives: BTreeSet<PluginId>,
    /// The hash of the package of each WebAssembly plugin.
    pub(crate) hashes: BTreeMap<PluginId, u64>,
    /// The graph of the plugins that run.
    pub(crate) graph: Resolved,
    /// The registry entries of the start, which stay until the instance stops.
    pub(crate) registry_data: crate::plugin::host::RegistryData,
    /// How to register the contracts of each WebAssembly plugin.
    pub(crate) providers: BTreeMap<PluginId, Provider>,
}

/// A plan, and the picture of the plugins that it makes.
pub(crate) struct Built {
    pub(crate) plan: ReloadPlan,
    pub(crate) next: Live,
}
