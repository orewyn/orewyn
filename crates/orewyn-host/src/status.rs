//! Each plugin as the management protocol lists it, from what the plan decided.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::config::PluginSettings;
use crate::model::{PluginState, PluginStatus};
use crate::plugin::{Manifest, Resolved, logs};

use crate::plugin::host::LoadReport;
use crate::plugin::host::collect::report_of;
use crate::plugin::host::events::PipelineSettings;
use crate::plugin::host::load::Loaded;
use crate::plugin::host::plan::unapproved;

/// Every plugin of `manifests`, off when `graph` leaves it out.
pub(crate) fn of(
    manifests: &[Arc<Manifest>],
    graph: &Resolved,
    settings: &PluginSettings,
) -> Vec<PluginStatus> {
    manifests
        .iter()
        .map(|m| {
            let off = graph.disabled.iter().find(|d| d.plugin == m.id);
            PluginStatus {
                id: m.id.to_string(),
                version: m.version.to_string(),
                state: off.map_or(PluginState::On, |_| PluginState::Off),
                reason: off.map(|d| logs::cut(&d.reason)),
                // The plan has parsed the keys already, so this cannot fail.
                permissions: unapproved(m, settings).unwrap_or_default(),
            }
        })
        .collect()
}

/// What started and what did not, which the management protocol is told too.
pub(crate) fn at_start(
    pipeline: &PipelineSettings<'_>,
    manifests: &[Arc<Manifest>],
    graph: &Resolved,
    settings: &PluginSettings,
    loaded: &Loaded,
) -> LoadReport {
    let report = report_of(graph, loaded);
    let mut plugins = of(manifests, graph, settings);
    let mut failed = BTreeSet::new();
    for plugin in plugins.iter_mut().filter(|p| p.state == PluginState::On) {
        if let Some((_, why)) = report.disabled.iter().find(|(id, _)| id == &plugin.id) {
            (plugin.state, plugin.reason) = (PluginState::Off, Some(logs::cut(why)));
            failed.insert(plugin.id.clone());
        }
    }
    pipeline.commands.access.start_plugins(plugins, failed);
    report
}
