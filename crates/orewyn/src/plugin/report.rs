//! The conflict report: plugins that could fight over an event field are
//! found when the instance starts, not while players play
//! ([ADR-0039](../../../docs/adr/ADR-0039-the-global-rank-list.md)).

use std::collections::BTreeMap;
use std::fmt;

use crate::plugin::band::Band;
use crate::plugin::events::{DecisionKind, EventDef, MergeRule, host_events};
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

fn find<'a>(id: &str, defs: &'a [&'a EventDef]) -> Option<&'a EventDef> {
    defs.iter().copied().find(|e| e.id == id)
}

/// Finds every conflict among the plugins that will run. The result does
/// not depend on the order of `plugins` or of the config keys.
#[must_use]
// complexity: 29, from before the limit (#1446)
pub fn conflict_report(
    plugins: &[&Manifest],
    bands: &BTreeMap<PluginId, Band>,
    rank: &[PluginId],
) -> Report {
    let mut defs: Vec<&EventDef> = host_events().iter().collect();
    defs.extend(plugins.iter().flat_map(|m| m.defines.values()));
    let band_of = |m: &Manifest| bands.get(&m.id).copied().unwrap_or(m.band);
    let mut groups: BTreeMap<(String, String, DecisionKind, Band), Vec<PluginId>> = BTreeMap::new();
    let mut report = Report::default();
    for m in plugins {
        for (event, sub) in &m.events {
            let Some(def) = find(event, &defs) else {
                report.errors.push(Problem::Unknown {
                    plugin: m.id.clone(),
                    what: format!("subscribes to {event}, which no enabled plugin or host defines"),
                });
                continue;
            };
            for (field, kinds) in sub.declared(def) {
                let Some(fd) = def.field(&field) else {
                    report.errors.push(Problem::Unknown {
                        plugin: m.id.clone(),
                        what: format!("{event} has no field `{field}`"),
                    });
                    continue;
                };
                for kind in kinds {
                    if kind == DecisionKind::Allow && band_of(m) != Band::Admin {
                        report.errors.push(Problem::AllowOutsideAdmin {
                            plugin: m.id.clone(),
                            event: event.clone(),
                            field: field.clone(),
                            band: band_of(m),
                        });
                    }
                    if kind.needs_rank() || fd.rule == MergeRule::Pipeline {
                        groups
                            .entry((event.clone(), field.clone(), kind, band_of(m)))
                            .or_default()
                            .push(m.id.clone());
                    }
                }
            }
        }
    }
    for ((event, field, kind, band), mut ids) in groups {
        ids.sort();
        ids.dedup();
        if ids.len() < 2 || ids.iter().all(|i| rank.contains(i)) {
            continue;
        }
        report.errors.push(if kind == DecisionKind::Transform {
            Problem::UnrankedPipeline {
                event,
                field,
                band,
                plugins: ids,
            }
        } else {
            Problem::Conflict {
                event,
                field,
                kind,
                band,
                plugins: ids,
            }
        });
    }
    let (warnings, errors): (Vec<_>, Vec<_>) =
        report.errors.into_iter().partition(|p| !p.is_error());
    report.errors = errors;
    report.warnings = warnings;
    report.errors.sort();
    report.warnings.sort();
    report
}
