//! The event inspector: each state change and each decision of each event,
//! in a bounded buffer and, if the admin asks, in a JSON lines file
//! ([ADR 0049](../../../../docs/adr/0049-the-inspector-format.md)).

mod writer;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use super::decision::Outcome;
use super::resolve::Record;
use super::state::Core;

/// The version of the line format.
pub const FORMAT: u32 = 1;
/// Records kept in memory.
const RING: usize = 16_384;
/// Records waiting for the writer.
const OUTBOX: usize = 8_192;

/// How the inspector is set up.
#[derive(Debug, Clone, Default)]
pub struct InspectorSettings {
    /// Whether the file is written. The memory buffer is always on.
    pub enabled: bool,
    /// The file.
    pub path: PathBuf,
    /// The file stops growing at this size, in MiB.
    pub max_mib: u64,
}

/// The inspector. The kernel writes to it; tests and admins read it.
#[derive(Debug)]
pub struct Inspector {
    ring: Mutex<VecDeque<Value>>,
    outbox: Option<SyncSender<Value>>,
    dropped: Arc<AtomicU64>,
}

impl Inspector {
    /// Starts the inspector and, if enabled, the background writer.
    #[must_use]
    pub fn new(settings: &InspectorSettings) -> Self {
        let dropped = Arc::new(AtomicU64::new(0));
        let outbox = settings
            .enabled
            .then(|| writer::spawn(settings, Arc::clone(&dropped), OUTBOX))
            .flatten();
        Self {
            ring: Mutex::new(VecDeque::new()),
            outbox,
            dropped,
        }
    }

    fn push(&self, line: Value) {
        let full = self
            .outbox
            .as_ref()
            .is_some_and(|tx| matches!(tx.try_send(line.clone()), Err(TrySendError::Full(_))));
        if full {
            // The tick never waits for the writer; the file says how many lines it lost.
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        if let Ok(mut ring) = self.ring.lock() {
            if ring.len() >= RING {
                ring.pop_front();
            }
            ring.push_back(line);
        }
    }

    /// A state change of an event.
    pub fn state(&self, tick: u64, core: &Core, state: &str) {
        self.push(json!({
            "v": FORMAT, "tick": tick, "event": core.id, "parent": core.parent,
            "type": core.event, "state": state,
            "world": (!core.world.is_empty()).then_some(&core.world),
        }));
    }

    /// One decision with what became of it.
    pub fn decision(&self, tick: u64, core: &Core, r: &Record) {
        let (outcome, why) = outcome(&r.outcome);
        self.push(json!({
            "v": FORMAT, "tick": tick, "event": core.id, "type": core.event,
            "decision": {
                "plugin": r.origin.plugin.as_str(), "band": r.origin.band.as_str(),
                "field": r.field, "kind": r.kind.as_str(), "value": r.value,
                "outcome": outcome, "why": why,
            },
        }));
    }

    /// A plugin that timed out, trapped or passed the soft deadline in a call.
    pub fn fault(&self, tick: u64, event: &str, plugin: &str, field: &str, what: &str) {
        self.push(json!({
            "v": FORMAT, "tick": tick, "type": event,
            "decision": { "plugin": plugin, "field": field, "outcome": what },
        }));
    }

    /// A note about an event: a cut chain, a deferral, an empty clamp.
    pub fn note(&self, tick: u64, core: Option<&Core>, note: &str) {
        self.push(json!({
            "v": FORMAT, "tick": tick, "event": core.map(|c| c.id),
            "type": core.map(|c| &c.event), "note": note,
        }));
    }

    /// The records in memory, oldest first.
    #[must_use]
    pub fn records(&self) -> Vec<Value> {
        self.ring
            .lock()
            .map(|r| r.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Lines lost because the writer fell behind.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

fn outcome(o: &Outcome) -> (&'static str, Option<String>) {
    match o {
        Outcome::Won => ("won", None),
        Outcome::Agreed => ("agreed", None),
        Outcome::Combined => ("combined", None),
        Outcome::Lost(w) => ("lost", Some(w.as_str().to_owned())),
        Outcome::Dropped(check) => ("dropped", Some(check.clone())),
        Outcome::TimedOut => ("timed-out", None),
        Outcome::Overran => ("overran", None),
    }
}
