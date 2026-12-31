//! What a call that gave no valid answer does to an event: a field that fails closed is
//! cancelled, and so is an event that needs the answer of the plugin
//! ([ADR-3521](../../../../../docs/adr/ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_contracts::{Band, CANCEL, EventDef, MergeRule, Timeout};

use crate::kernel::events::decision::Origin;
use crate::kernel::events::resolve::Decided;
use crate::kernel::events::wire::{Decision, Op};

/// What was wrong with the answer of a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultKind {
    /// A trap or a hard deadline.
    TimedOut,
    /// It answered, but not with decisions that count for each event.
    Unusable,
    /// The soft deadline passed; the decisions still count.
    Overran,
}

/// What a plugin's failed or slow call affects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// The plugin and its band.
    pub origin: Origin,
    /// What happened.
    pub kind: FaultKind,
    /// The fields the plugin declared for the event.
    pub fields: Vec<String>,
    /// The items that were in the plugin's batch, by index.
    pub items: Vec<usize>,
    /// Those of `items` that need the answer of this plugin.
    pub needed: Vec<usize>,
}

impl Fault {
    /// Whether nobody knows what the plugin would have decided.
    pub(crate) const fn is_unanswered(&self) -> bool {
        !matches!(self.kind, FaultKind::Overran)
    }

    /// The fields of `item` that this fault cancels, each with the origin of the cancel. No Allow
    /// lifts the cancel of a needed answer, so it counts as one of the admin band.
    fn cancels(&self, def: &EventDef, item: usize) -> Vec<(Origin, String)> {
        if self.needed.contains(&item) {
            let origin = Origin {
                band: Band::Admin,
                ..self.origin.clone()
            };
            return vec![(origin, CANCEL.to_owned())];
        }
        let closed = |name: &&String| {
            def.field(name)
                .is_some_and(|f| f.timeout == Timeout::Closed && f.rule == MergeRule::Veto)
        };
        let fields = self.fields.iter().filter(closed);
        fields.map(|f| (self.origin.clone(), f.clone())).collect()
    }
}

fn unanswered_of(faults: &[Fault], item: usize) -> impl Iterator<Item = &Fault> {
    let of_item = move |f: &&Fault| f.is_unanswered() && f.items.contains(&item);
    faults.iter().filter(of_item)
}

/// The plugins that gave no decisions for `item`, with their fields.
pub(super) fn unanswered(faults: &[Fault], item: usize) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    for f in unanswered_of(faults, item) {
        let plugin = f.origin.plugin.to_string();
        out.extend(f.fields.iter().map(|field| (plugin.clone(), field.clone())));
    }
    out
}

/// The Cancels of the plugins that gave no answer for `item`.
pub(super) fn closed_cancels(
    def: &EventDef,
    faults: &[Fault],
    item: usize,
) -> (Vec<Decided>, Vec<(String, String)>) {
    let mut out = Vec::new();
    let mut by = BTreeMap::new();
    for f in unanswered_of(faults, item) {
        for (origin, field) in f.cancels(def, item) {
            by.insert(origin.plugin.to_string(), field.clone());
            out.push(Decided {
                origin,
                decision: Decision {
                    field,
                    op: Op::Cancel,
                },
            });
        }
    }
    (out, by.into_iter().collect())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;
    use crate::kernel::events::resolve::{Defaults, resolve};

    fn origin(plugin: &str, band: Band) -> Origin {
        Origin {
            band,
            rank: 0,
            plugin: plugin.parse().unwrap(),
        }
    }

    /// Whether chat is cancelled when `a:check` gave no answer and an admin plugin allows it.
    fn cancelled(kind: FaultKind, closed: bool) -> bool {
        let events = orewyn_contracts::host_events();
        let def = events.iter().find(|e| e.id == "orewyn:player/chat");
        let fault = Fault {
            origin: origin("a:check", Band::Cosmetic),
            kind,
            fields: vec!["message".to_owned()],
            items: vec![0],
            needed: if closed { vec![0] } else { Vec::new() },
        };
        let (mut decided, _) = closed_cancels(def.unwrap(), &[fault], 0);
        decided.push(Decided {
            origin: origin("a:admin", Band::Admin),
            decision: Decision {
                field: CANCEL.to_owned(),
                op: Op::Allow,
            },
        });
        let nothing = Defaults::default();
        resolve(def.unwrap(), &decided, &BTreeMap::new(), &nothing).cancelled
    }

    #[test]
    fn a_needed_answer_that_is_missing_cancels_and_no_allow_lifts_that() {
        assert!(cancelled(FaultKind::TimedOut, true));
        assert!(cancelled(FaultKind::Unusable, true));
        assert!(!cancelled(FaultKind::Overran, true));
        assert!(!cancelled(FaultKind::TimedOut, false));
    }
}
