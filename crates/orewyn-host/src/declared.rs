//! The registry entries and tags that the plugins of a start declare. They are read before
//! any plugin runs, because clients and the worlds get them with vanilla's
//! ([ADR-2615](../../../docs/adr/ADR-2615-plugins-add-registry-entries-as-data.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::config::{InstanceMode, PluginSettings};
use crate::plugin::{
    DataFiles, Manifest, ManifestError, PluginId, REGISTRY_WRITE, Resolved, add_data, resolve,
};

use crate::plugin::host::collect::collect_manifests;
use crate::plugin::host::discover::discover;
use crate::plugin::host::error::BootError;
use crate::plugin::host::native::NativePlugin;
use crate::plugin::host::plan::{defined, off_by_config};

/// What one plugin declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// Its files, by path.
    pub files: DataFiles,
    /// Whether its manifest asks for the permission to add entries.
    pub may_add: bool,
}

/// A plugin that does not load because of its files.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// The files that it declared.
    pub files: DataFiles,
    /// The first file that is wrong, and why.
    pub why: String,
}

/// What the start made of the files of the plugins. A reload is measured against it.
#[derive(Debug, Clone, Default)]
pub struct RegistryData {
    /// The files of each plugin whose entries hold until the instance stops.
    pub held: BTreeMap<PluginId, DataFiles>,
    /// The plugins that do not load because of their files.
    pub refused: BTreeMap<PluginId, Refusal>,
}

/// Whether an instance with these settings reads the entries of its plugins. A proxy and a
/// service instance have no worlds of their own.
const fn reads_entries(settings: &PluginSettings) -> bool {
    matches!(settings.mode, InstanceMode::Standalone | InstanceMode::Game)
}

/// Keeps a plugin that the start refused off while its files are the same.
pub(crate) fn keep_refused(
    data: &RegistryData,
    settings: &PluginSettings,
    manifests: &[Arc<Manifest>],
    off: &mut BTreeMap<PluginId, String>,
) {
    if !reads_entries(settings) {
        return;
    }
    for m in manifests {
        let refused = data.refused.get(&m.id).filter(|r| r.files == m.data);
        if let Some(refused) = refused {
            off.entry(m.id.clone())
                .or_insert_with(|| refused.why.clone());
        }
    }
}

/// Fails if a plugin that would run has other files than the entries that hold. A plugin
/// that leaves keeps its entries until the next start.
pub(crate) fn unchanged(
    data: &RegistryData,
    settings: &PluginSettings,
    graph: &Resolved,
    manifests: &[Arc<Manifest>],
) -> Result<(), String> {
    if !reads_entries(settings) {
        return Ok(());
    }
    let none = DataFiles::new();
    let changed = manifests
        .iter()
        .filter(|m| graph.enabled.contains(&m.id))
        .find(|m| data.held.get(&m.id).unwrap_or(&none) != &m.data);
    match changed {
        Some(m) => Err(format!(
            "{} changes its registry entries or tags; restart the instance",
            m.id
        )),
        None => Ok(()),
    }
}

/// The manifest of a native plugin, with the files that it passes.
pub(crate) fn native_manifest(native: &dyn NativePlugin) -> Result<Manifest, BootError> {
    let bad = |source| BootError::Manifest {
        file: "a native plugin".to_owned(),
        source,
    };
    let mut manifest = Manifest::parse(native.manifest()).map_err(bad)?;
    let mut files = DataFiles::new();
    for (path, text) in native.data() {
        let json = serde_json::from_str(&text)
            .map_err(|e| bad(ManifestError::Data(format!("{path}: {e}"))))?;
        files.insert(path, json);
    }
    add_data(std::slice::from_mut(&mut manifest), files);
    Ok(manifest)
}

/// The files of each plugin that the settings let start, without those of `refused`.
///
/// # Errors
///
/// A problem that stops the start: an unreadable package or a graph that does not resolve.
pub fn declared_data(
    settings: &PluginSettings,
    natives: &[Box<dyn NativePlugin>],
    refused: &BTreeSet<PluginId>,
) -> Result<BTreeMap<PluginId, Declared>, BootError> {
    let packages = discover(&settings.dir)?;
    let manifests = collect_manifests(&packages, natives.iter().map(AsRef::as_ref))?;
    if manifests.iter().all(|m| m.data.is_empty()) {
        return Ok(BTreeMap::new());
    }
    let mut off = off_by_config(&manifests, settings)?;
    for id in refused {
        off.insert(id.clone(), "its registry entries are refused".to_owned());
    }
    let graph = resolve(&manifests, &off, &defined(&manifests))?;
    Ok(manifests
        .into_iter()
        .filter(|m| !m.data.is_empty() && graph.enabled.contains(&m.id))
        .map(|m| {
            let may_add = m.permissions.request.contains(REGISTRY_WRITE);
            (
                m.id.clone(),
                Declared {
                    files: m.data.clone(),
                    may_add,
                },
            )
        })
        .collect())
}
