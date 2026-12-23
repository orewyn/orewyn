//! The manifests of the packages and the foundations, and what loaded.

use std::collections::BTreeMap;

use orewyn_plugin::{Manifest, PluginId};

use crate::error::BootError;
use crate::host::LoadReport;
use crate::load::Origin;
use crate::native::NativeFoundation;

type Collected = (
    Vec<Manifest>,
    BTreeMap<PluginId, Origin>,
    BTreeMap<PluginId, Box<dyn NativeFoundation>>,
);

/// The manifests of the packages and of the native foundations, and where each comes from.
pub(crate) fn collect(
    packages: &[crate::discover::Package],
    natives: Vec<Box<dyn NativeFoundation>>,
) -> Result<Collected, BootError> {
    let mut manifests: Vec<Manifest> = Vec::new();
    let mut origins = BTreeMap::new();
    for (n, p) in packages.iter().enumerate() {
        for m in &p.manifests {
            origins.insert(m.id.clone(), Origin::Wasm(n));
            manifests.push(m.clone());
        }
    }
    let mut native_map: BTreeMap<PluginId, Box<dyn NativeFoundation>> = BTreeMap::new();
    for n in natives {
        let m = Manifest::parse(n.manifest()).map_err(|source| BootError::Manifest {
            file: "a native foundation".to_owned(),
            source,
        })?;
        if m.kind.is_extension() {
            return Err(BootError::Manifest {
                file: "a native foundation".to_owned(),
                source: orewyn_plugin::ManifestError::Invalid {
                    plugin: m.id.to_string(),
                    reason: "a native plugin must have the kind `foundation` alone: only \
                             WebAssembly plugins can be extensions"
                        .to_owned(),
                },
            });
        }
        origins.insert(m.id.clone(), Origin::Native);
        native_map.insert(m.id.clone(), n);
        manifests.push(m);
    }
    Ok((manifests, origins, native_map))
}

pub(crate) fn report_of(
    graph: &orewyn_plugin::Resolved,
    loaded: &crate::load::Loaded,
) -> LoadReport {
    let mut report = LoadReport::default();
    for d in &graph.disabled {
        report
            .disabled
            .push((d.plugin.to_string(), d.reason.clone()));
    }
    report.loaded = loaded
        .slots
        .iter()
        .map(|s| s.id().to_string())
        .chain(
            loaded
                .world_plugins
                .iter()
                .map(|w| w.manifest.id.to_string()),
        )
        .collect();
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
        tracing::info!(plugin = %line, "plugin started");
    }
    report
}
