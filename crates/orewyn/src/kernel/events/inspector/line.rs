//! One inspector record as the kernel keeps it: the parts, not the text.
//! The tick only stores it; whoever reads the record turns it into JSON.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};

use super::FORMAT;
use crate::kernel::events::decision::Outcome;

/// The names that records share: event types, worlds, plugins and fields.
/// The catalog and the config bound how many there are. A record keeps the
/// number of a name, so keeping and dropping a record touches no shared
/// count and no allocation
/// ([ADR-0163](../../../../../docs/adr/ADR-0163-events-under-load.md)).
#[derive(Debug, Default)]
pub(super) struct Names {
    list: Vec<Arc<str>>,
    index: BTreeMap<Arc<str>, u32>,
    /// The names used last. Events come in runs of one type and one world,
    /// so most lookups end here and never reach the map.
    recent: [u32; RECENT],
    next: usize,
}

/// Names that [`Names::id`] finds without the map.
const RECENT: usize = 4;

impl Names {
    /// The number of `name`; only the first use of a name allocates.
    pub(super) fn id(&mut self, name: &str) -> u32 {
        for id in self.recent {
            if self.list.get(id as usize).is_some_and(|n| **n == *name) {
                return id;
            }
        }
        let id = if let Some(id) = self.index.get(name) {
            *id
        } else {
            let id = u32::try_from(self.list.len()).unwrap_or(u32::MAX);
            let new: Arc<str> = name.into();
            self.list.push(Arc::clone(&new));
            self.index.insert(new, id);
            id
        };
        if let Some(slot) = self.recent.get_mut(self.next) {
            *slot = id;
        }
        self.next = (self.next + 1) % RECENT;
        id
    }

    /// The name with this number.
    fn name(&self, id: u32) -> Arc<str> {
        self.list
            .get(id as usize)
            .map_or_else(|| Arc::from(""), Arc::clone)
    }
}

/// One record. `N` is how it names things: a number in the buffer, the
/// name itself on the way to the file or a reader.
#[derive(Debug, Clone)]
pub(super) struct Line<N> {
    pub tick: u64,
    pub what: What<N>,
}

/// What a record is about.
#[derive(Debug, Clone)]
pub(super) enum What<N> {
    /// A state change of an event.
    State {
        event: u64,
        parent: Option<u64>,
        kind: N,
        state: &'static str,
        world: Option<N>,
    },
    /// A decision and what became of it.
    Decision {
        event: u64,
        kind: N,
        plugin: N,
        band: &'static str,
        field: N,
        decides: &'static str,
        value: Box<str>,
        outcome: Outcome,
    },
    /// A plugin that did not answer in time or at all.
    Fault {
        kind: N,
        plugin: N,
        field: N,
        what: &'static str,
    },
    /// A note, about an event or about none.
    Note {
        event: Option<(u64, N)>,
        note: Box<str>,
    },
}

impl Line<u32> {
    /// The record with its names, for the file or a reader.
    pub(super) fn named(&self, names: &Names) -> Line<Arc<str>> {
        let n = |id: &u32| names.name(*id);
        let what = match &self.what {
            What::State {
                event,
                parent,
                kind,
                state,
                world,
            } => What::State {
                event: *event,
                parent: *parent,
                kind: n(kind),
                state,
                world: world.as_ref().map(n),
            },
            What::Decision {
                event,
                kind,
                plugin,
                band,
                field,
                decides,
                value,
                outcome,
            } => What::Decision {
                event: *event,
                kind: n(kind),
                plugin: n(plugin),
                band,
                field: n(field),
                decides,
                value: value.clone(),
                outcome: outcome.clone(),
            },
            What::Fault {
                kind,
                plugin,
                field,
                what,
            } => What::Fault {
                kind: n(kind),
                plugin: n(plugin),
                field: n(field),
                what,
            },
            What::Note { event, note } => What::Note {
                event: event.as_ref().map(|(id, kind)| (*id, n(kind))),
                note: note.clone(),
            },
        };
        Line {
            tick: self.tick,
            what,
        }
    }
}

impl Line<Arc<str>> {
    /// The record in the format of the inspector file.
    pub(super) fn json(&self) -> Value {
        let tick = self.tick;
        match &self.what {
            What::State {
                event,
                parent,
                kind,
                state,
                world,
            } => json!({
                "v": FORMAT, "tick": tick, "event": event, "parent": parent,
                "type": **kind, "state": state, "world": world.as_deref(),
            }),
            What::Decision {
                event,
                kind,
                plugin,
                band,
                field,
                decides,
                value,
                outcome,
            } => {
                let (outcome, why) = describe(outcome);
                json!({
                    "v": FORMAT, "tick": tick, "event": event, "type": **kind,
                    "decision": {
                        "plugin": **plugin, "band": band, "field": **field,
                        "kind": decides, "value": **value,
                        "outcome": outcome, "why": why,
                    },
                })
            }
            What::Fault {
                kind,
                plugin,
                field,
                what,
            } => json!({
                "v": FORMAT, "tick": tick, "type": **kind,
                "decision": { "plugin": **plugin, "field": **field, "outcome": what },
            }),
            What::Note { event, note } => json!({
                "v": FORMAT, "tick": tick, "event": event.as_ref().map(|e| e.0),
                "type": event.as_ref().map(|e| &*e.1), "note": **note,
            }),
        }
    }
}

fn describe(outcome: &Outcome) -> (&'static str, Option<&str>) {
    match outcome {
        Outcome::Won => ("won", None),
        Outcome::Agreed => ("agreed", None),
        Outcome::Combined => ("combined", None),
        Outcome::Lost(w) => ("lost", Some(w.as_str())),
        Outcome::Dropped(check) => ("dropped", Some(check)),
        Outcome::TimedOut => ("timed-out", None),
        Outcome::Overran => ("overran", None),
    }
}
