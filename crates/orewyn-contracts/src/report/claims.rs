//! What each plugin claims of the event fields, and where the claims clash.

use std::collections::BTreeMap;

use super::Problem;
use crate::plugin::band::Band;
use crate::plugin::events::{DecisionKind, EventDef, MergeRule};
use crate::plugin::id::PluginId;
use crate::plugin::manifest::{EventSub, Manifest};

/// The plugins that use one kind on one field of an event, in one band, each with its
/// subscription.
pub(super) type Groups<'a> =
    BTreeMap<(String, String, DecisionKind, Band), Vec<(PluginId, &'a EventSub)>>;

fn find<'a>(id: &str, defs: &'a [&'a EventDef]) -> Option<&'a EventDef> {
    defs.iter().copied().find(|e| e.id == id)
}

/// Adds the claims of `m`, which is in `band`, to `groups`, and what is wrong with them
/// alone to `errors`.
pub(super) fn gather<'a>(
    m: &'a Manifest,
    band: Band,
    defs: &[&EventDef],
    errors: &mut Vec<Problem>,
    groups: &mut Groups<'a>,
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
                        .push((m.id.clone(), sub));
                }
            }
        }
    }
}

/// The problem of one group: its plugins that can decide the same event as another one of
/// them, where the rank does not order the two.
pub(super) fn clash(
    (event, field, kind, band): (String, String, DecisionKind, Band),
    claims: &[(PluginId, &EventSub)],
    rank: &[PluginId],
) -> Option<Problem> {
    let meets = |(id, sub): &(PluginId, &EventSub)| {
        claims.iter().any(|(other, theirs)| {
            other != id && sub.shares_items(theirs) && !(rank.contains(id) && rank.contains(other))
        })
    };
    let mut ids: Vec<PluginId> = claims
        .iter()
        .filter(|claim| meets(claim))
        .map(|(id, _)| id.clone())
        .collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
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
