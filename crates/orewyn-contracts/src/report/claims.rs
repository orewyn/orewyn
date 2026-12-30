//! What each plugin claims of the event fields, and where the claims clash.

use std::collections::BTreeMap;

use super::Problem;
use crate::plugin::band::Band;
use crate::plugin::events::{DecisionKind, EventDef, MergeRule};
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

/// The plugins that use one kind on one field of an event, in one band.
pub(super) type Groups = BTreeMap<(String, String, DecisionKind, Band), Vec<PluginId>>;

fn find<'a>(id: &str, defs: &'a [&'a EventDef]) -> Option<&'a EventDef> {
    defs.iter().copied().find(|e| e.id == id)
}

/// Adds the claims of `m`, which is in `band`, to `groups`, and what is wrong with them
/// alone to `errors`.
pub(super) fn gather(
    m: &Manifest,
    band: Band,
    defs: &[&EventDef],
    errors: &mut Vec<Problem>,
    groups: &mut Groups,
) {
    for (event, sub) in &m.events {
        let Some(def) = find(event, defs) else {
            errors.push(Problem::Unknown {
                plugin: m.id.clone(),
                what: format!("subscribes to {event}, which no enabled plugin or host defines"),
            });
            continue;
        };
        for (field, kinds) in sub.declared(def) {
            let Some(fd) = def.field(&field) else {
                errors.push(Problem::Unknown {
                    plugin: m.id.clone(),
                    what: format!("{event} has no field `{field}`"),
                });
                continue;
            };
            for kind in kinds {
                if kind == DecisionKind::Allow && band != Band::Admin {
                    errors.push(Problem::AllowOutsideAdmin {
                        plugin: m.id.clone(),
                        event: event.clone(),
                        field: field.clone(),
                        band,
                    });
                }
                if kind.needs_rank() || fd.rule == MergeRule::Pipeline {
                    groups
                        .entry((event.clone(), field.clone(), kind, band))
                        .or_default()
                        .push(m.id.clone());
                }
            }
        }
    }
}

/// The problem of one group, when it has two plugins or more that are not all ranked.
pub(super) fn clash(
    (event, field, kind, band): (String, String, DecisionKind, Band),
    mut ids: Vec<PluginId>,
    rank: &[PluginId],
) -> Option<Problem> {
    ids.sort();
    ids.dedup();
    if ids.len() < 2 || ids.iter().all(|i| rank.contains(i)) {
        return None;
    }
    Some(if kind == DecisionKind::Transform {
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
    })
}
