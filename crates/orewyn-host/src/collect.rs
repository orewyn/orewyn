//! The manifests of the packages and the native plugins, and what loaded.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::plugin::{Manifest, PluginId};

use crate::plugin::host::boot::LoadReport;
use crate::plugin::host::declared::native_manifest;
use crate::plugin::host::error::BootError;
use crate::plugin::host::load::Origin;
use crate::plugin::host::native::NativePlugin;

type Collected = (
    Vec<Arc<Manifest>>,
    BTreeMap<PluginId, Origin>,
    BTreeMap<PluginId, Box<dyn NativePlugin>>,
);

/// The manifests of the packages and of the native plugins.
pub(crate) fn collect_manifests<'a>(
    packages: &[crate::plugin::host::discover::Package],
    natives: impl Iterator<Item = &'a dyn NativePlugin>,
) -> Result<Vec<Arc<Manifest>>, BootError> {
    let mut manifests: Vec<Arc<Manifest>> = packages
        .iter()
        .flat_map(|p| p.manifests.iter().cloned())
        .collect();
    for n in natives {
        manifests.push(Arc::new(native_manifest(n)?));
    }
    Ok(manifests)
}

/// The manifests of the packages and of the native plugins, and where each comes from.
pub(crate) fn collect(
    packages: &[crate::plugin::host::discover::Package],
    natives: Vec<Box<dyn NativePlugin>>,
) -> Result<Collected, BootError> {
    let mut manifests: Vec<Arc<Manifest>> = Vec::new();
    let mut origins = BTreeMap::new();
    for (n, p) in packages.iter().enumerate() {
        for m in &p.manifests {
            origins.insert(m.id.clone(), Origin::Wasm(n));
            manifests.push(Arc::clone(m));
        }
    }
    let mut native_map: BTreeMap<PluginId, Box<dyn NativePlugin>> = BTreeMap::new();
    for n in natives {
        let m = native_manifest(n.as_ref())?;
        origins.insert(m.id.clone(), Origin::Native);
        native_map.insert(m.id.clone(), n);
        manifests.push(Arc::new(m));
    }
    Ok((manifests, origins, native_map))
}

/// Says once for each plugin that its manifest has a key that does nothing.
pub(crate) fn warn_removed_keys(manifests: &[Arc<Manifest>]) {
    for m in manifests.iter().filter(|m| m.has_removed_kind) {
        tracing::warn!(plugin.id = %m.id, "the manifest has the key `kind`, which does nothing: remove it");
    }
}

pub(crate) fn report_of(
    graph: &crate::plugin::Resolved,
    loaded: &crate::plugin::host::load::Loaded,
) -> LoadReport {
    let mut report = LoadReport::default();
    for d in &graph.disabled {
        report
            .disabled
            .push((d.plugin.to_string(), d.reason.clone()));
    }
    report.loaded = loaded.slots.iter().map(|s| s.id().to_string()).collect();
    report.loaded.sort();
    for id in graph
        .enabled
        .iter()
        .filter(|i| !report.loaded.contains(&i.to_string()))
    {
        let why = loaded.failed.iter().find(|(f, _)| f == id).map_or_else(
            || "a plugin it needs did not start".to_owned(),
            |(_, r)| r.clone(),
        );
        report.disabled.push((id.to_string(), why));
    }
    for line in &report.loaded {
        tracing::info!(plugin.id = %line, "plugin started");
    }
    report
}
