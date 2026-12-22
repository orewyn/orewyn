//! One inspector record as the kernel keeps it: the parts, not the text.
//! The tick only stores it; whoever reads the record turns it into JSON.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Value, json};

use super::FORMAT;
use crate::events::decision::Outcome;

/// The names that records share: event types, worlds, plugins and fields.
/// The catalog and the config bound how many there are.
#[derive(Debug, Default)]
pub(super) struct Names(BTreeSet<Arc<str>>);

impl Names {
    /// The shared copy of `name`; only the first use of a name allocates.
    pub(super) fn share(&mut self, name: &str) -> Arc<str> {
        if let Some(known) = self.0.get(name) {
            return Arc::clone(known);
        }
        let new: Arc<str> = name.into();
        self.0.insert(Arc::clone(&new));
        new
    }
}

/// One record.
#[derive(Debug, Clone)]
pub(super) struct Line {
    pub tick: u64,
    pub what: What,
}

/// What a record is about.
#[derive(Debug, Clone)]
pub(super) enum What {
    /// A state change of an event.
    State {
        event: u64,
        parent: Option<u64>,
        kind: Arc<str>,
        state: &'static str,
        world: Option<Arc<str>>,
    },
    /// A decision and what became of it.
    Decision {
        event: u64,
        kind: Arc<str>,
        plugin: Arc<str>,
        band: &'static str,
        field: Arc<str>,
        decides: &'static str,
        value: Box<str>,
        outcome: Outcome,
    },
    /// A plugin that did not answer in time or at all.
    Fault {
        kind: Arc<str>,
        plugin: Arc<str>,
        field: Arc<str>,
        what: &'static str,
    },
    /// A note, about an event or about none.
    Note {
        event: Option<(u64, Arc<str>)>,
        note: Box<str>,
    },
}

impl Line {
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
