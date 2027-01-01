//! The conflict report: plugins that could fight over an event field are
//! found when the instance starts, not while players play
//! ([ADR-0039](../../../docs/adr/ADR-0039-the-global-rank-list.md)).

use std::collections::BTreeMap;
use std::fmt;

mod claims;

use claims::Groups;

use crate::plugin::band::Band;
use crate::plugin::events::{DecisionKind, EventDef, host_events};
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;
use crate::plugin::visible::visible;

/// One thing the report found.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Problem {
    /// Plugins of one band use one kind on one field, and not all are ranked.
    Conflict {
        /// The event.
        event: String,
        /// The field.
        field: String,
        /// Override or Set.
        kind: DecisionKind,
        /// The band, after the config moved plugins.
        band: Band,
        /// The plugins, sorted.
        plugins: Vec<PluginId>,
    },
    /// A plugin outside the admin band declares Allow.
    AllowOutsideAdmin {
        /// The plugin.
        plugin: PluginId,
        /// The event.
        event: String,
        /// The field.
        field: String,
        /// Its band.
        band: Band,
    },
    /// A plugin subscribes to an event that nobody defines, or to a field it does not have.
    Unknown {
        /// The plugin.
        plugin: PluginId,
        /// What is wrong.
        what: String,
    },
    /// Plugins of one band transform one field and are not all ranked: they run in plugin-ID order.
    UnrankedPipeline {
        /// The event.
        event: String,
        /// The field.
        field: String,
        /// The band.
        band: Band,
        /// The plugins, sorted.
        plugins: Vec<PluginId>,
    },
}

impl Problem {
    /// Whether the problem stops the start.
    #[must_use]
    pub const fn is_error(&self) -> bool {
        !matches!(self, Self::UnrankedPipeline { .. })
    }
}

fn list(plugins: &[PluginId]) -> String {
    plugins
        .iter()
        .map(PluginId::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict {
                event,
                field,
                kind,
                band,
                plugins,
            } => write!(
                f,
                "conflict: {} all use `{}` on `{}` of {} in the {band} band.\n    fix: add them to `events.rank` (the first wins), or move one to another band with `band = \"...\"` in its [plugins.\"id\"] table",
                list(plugins),
                kind.as_str(),
                visible(field),
                visible(event)
            ),
            Self::AllowOutsideAdmin {
                plugin,
                event,
                field,
                band,
            } => write!(
                f,
                "{plugin} declares `allow` on `{}` of {}, but it is in the {band} band; only the admin band can allow.\n    fix: move it to the admin band, or remove `allow` from its manifest",
                visible(field),
                visible(event)
            ),
            Self::Unknown { plugin, what } => write!(f, "{plugin}: {}", visible(what)),
            Self::UnrankedPipeline {
                event,
                field,
                band,
                plugins,
            } => write!(
                f,
                "warning: {} all transform `{}` of {} in the {band} band; they run in plugin-ID order.\n    fix: list them in `events.rank` to choose the order",
                list(plugins),
                visible(field),
                visible(event)
            ),
        }
    }
}

/// Everything that the check found, errors first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Problems that stop the start.
    pub errors: Vec<Problem>,
    /// Problems that do not.
    pub warnings: Vec<Problem>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.errors {
            writeln!(f, "error: {p}")?;
        }
        for p in &self.warnings {
            writeln!(f, "{p}")?;
        }
        Ok(())
    }
}

/// Finds every conflict among the plugins that will run. The result does
/// not depend on the order of `plugins` or of the config keys.
#[must_use]
pub fn conflict_report(
    plugins: &[&Manifest],
    bands: &BTreeMap<PluginId, Band>,
    rank: &[PluginId],
) -> Report {
    let mut defs: Vec<&EventDef> = host_events().iter().collect();
    defs.extend(plugins.iter().flat_map(|m| m.defines.values()));
    let mut groups = Groups::new();
    let mut report = Report::default();
    for m in plugins {
        let band = bands.get(&m.id).copied().unwrap_or(m.band);
        claims::gather(m, band, &defs, &mut report.errors, &mut groups);
    }
    let clashes = groups
        .into_iter()
        .filter_map(|(key, ids)| claims::clash(key, &ids, rank));
    report.errors.extend(clashes);
    let (warnings, errors): (Vec<_>, Vec<_>) =
        report.errors.into_iter().partition(|p| !p.is_error());
    report.errors = errors;
    report.warnings = warnings;
    report.errors.sort();
    report.warnings.sort();
    report
}
