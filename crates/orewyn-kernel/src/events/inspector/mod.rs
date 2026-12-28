//! The event inspector: each state change and each decision of each event,
//! in a bounded buffer and, if the admin asks, in a JSON lines file
//! ([ADR-0042](../../../../../docs/adr/ADR-0042-the-inspector-format.md)).

mod line;
mod writer;

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use line::{Line, Names, What};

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

/// The records in memory and the names that they share.
#[derive(Debug, Default)]
struct Kept {
    ring: VecDeque<Line<u32>>,
    names: Names,
}

/// The inspector. The kernel writes to it; tests and admins read it.
#[derive(Debug)]
pub struct Inspector {
    kept: Mutex<Kept>,
    outbox: Option<SyncSender<Line<Arc<str>>>>,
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
            kept: Mutex::default(),
            outbox,
            dropped,
        }
    }

    /// Keeps one record. `what` gets the shared names, so a record copies no
    /// name and builds no JSON on the tick.
    fn push(&self, tick: u64, what: impl FnOnce(&mut Names) -> What<u32>) {
        let Ok(mut kept) = self.kept.lock() else {
            return;
        };
        let what = what(&mut kept.names);
        let line = Line { tick, what };
        let full = self.outbox.as_ref().is_some_and(|tx| {
            let named = line.named(&kept.names);
            matches!(tx.try_send(named), Err(TrySendError::Full(_)))
        });
        if full {
            // The tick never waits for the writer; the file says how many lines it lost.
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
        if kept.ring.len() >= RING {
            kept.ring.pop_front();
        }
        kept.ring.push_back(line);
    }

    /// A state change of an event.
    pub fn state(&self, tick: u64, core: &Core, state: &'static str) {
        self.push(tick, |names| What::State {
            event: core.id,
            parent: core.parent,
            kind: names.id(&core.event),
            state,
            world: (!core.world.is_empty()).then(|| names.id(&core.world)),
        });
    }

    /// One decision with what became of it.
    pub fn decision(&self, tick: u64, core: &Core, r: &Record) {
        self.push(tick, |names| What::Decision {
            event: core.id,
            kind: names.id(&core.event),
            plugin: names.id(r.origin.plugin.as_str()),
            band: r.origin.band.as_str(),
            field: names.id(&r.field),
            decides: r.kind.as_str(),
            value: r.value.as_str().into(),
            outcome: r.outcome.clone(),
        });
    }

    /// A plugin that timed out, trapped or passed the soft deadline in a call.
    pub fn fault(&self, tick: u64, event: &str, plugin: &str, field: &str, what: &'static str) {
        self.push(tick, |names| What::Fault {
            kind: names.id(event),
            plugin: names.id(plugin),
            field: names.id(field),
            what,
        });
    }

    /// A note about an event: a cut chain, a deferral, an empty clamp.
    pub fn note(&self, tick: u64, core: Option<&Core>, note: &str) {
        self.push(tick, |names| What::Note {
            event: core.map(|c| (c.id, names.id(&c.event))),
            note: note.into(),
        });
    }

    /// The records in memory, oldest first.
    #[must_use]
    pub fn records(&self) -> Vec<Value> {
        self.kept
            .lock()
            .map(|k| k.ring.iter().map(|l| l.named(&k.names).json()).collect())
            .unwrap_or_default()
    }

    /// Lines lost because the writer fell behind.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}
