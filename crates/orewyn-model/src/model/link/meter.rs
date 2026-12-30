//! Where the edge counts each connection, and where the kernel takes the counts once a
//! tick. Shared memory, not a queue: a client cannot make it grow
//! ([ADR-0485](../../../../docs/adr/ADR-0485-connection-health.md)).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Instant;

use uuid::Uuid;

use crate::clock::SharedClock;
use crate::model::action::{Acted, ClientAction};
use crate::model::health::ConnectionHealth;

use super::EdgeLink;

#[derive(Debug, Default)]
struct Figures {
    clock: SharedClock,
    since_taken: ConnectionHealth,
    /// When the keep-alive that is not answered yet was sent.
    asked: Option<Instant>,
}

/// The counts of one connection. The edge holds it as long as the player is in play.
#[derive(Debug, Clone, Default)]
pub struct Meter(Arc<Mutex<Figures>>);

/// The meters of every connection in play.
#[derive(Debug, Clone)]
pub(super) struct Meters(Arc<Registry>);

#[derive(Debug)]
struct Registry {
    clock: SharedClock,
    all: Mutex<BTreeMap<Uuid, Weak<Mutex<Figures>>>>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // Counts stay usable after a panic elsewhere.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Meter {
    /// Adds what the edge read in one go.
    pub fn read(&self, read: &ConnectionHealth) {
        lock(&self.0).since_taken.add(read);
    }

    /// A keep-alive went out.
    pub fn asked(&self) {
        let mut figures = lock(&self.0);
        figures.asked = Some(figures.clock.now());
    }

    /// The keep-alive was answered after `ms` milliseconds.
    pub fn answered(&self, ms: u32) {
        let mut figures = lock(&self.0);
        figures.asked = None;
        figures.since_taken.round_trip_ms = Some(ms);
    }
}

impl EdgeLink {
    /// The counts of a player who entered play.
    #[must_use]
    pub fn meter(&self, uuid: Uuid) -> Meter {
        self.meters.open(uuid)
    }
}

impl Meters {
    pub(super) fn new(clock: SharedClock) -> Self {
        Self(Arc::new(Registry {
            clock,
            all: Mutex::default(),
        }))
    }

    pub(super) fn open(&self, uuid: Uuid) -> Meter {
        let meter = Meter(Arc::new(Mutex::new(Figures {
            clock: self.0.clock.clone(),
            ..Figures::default()
        })));
        let mut meters = lock(&self.0.all);
        meters.retain(|_, m| m.strong_count() > 0);
        meters.insert(uuid, Arc::downgrade(&meter.0));
        meter
    }

    /// The figures of each connection that sent something since the last take, which
    /// start again from nothing.
    pub(super) fn take(&self) -> Vec<Acted> {
        let meters = lock(&self.0.all);
        meters
            .iter()
            .filter_map(|(uuid, meter)| {
                let meter = meter.upgrade()?;
                let mut figures = lock(&meter);
                if figures.since_taken.packets() == 0 {
                    return None;
                }
                let mut health = figures.since_taken;
                health.waiting_ms = figures.asked.map_or(0, |at| {
                    u32::try_from(figures.clock.since(at).as_millis()).unwrap_or(u32::MAX)
                });
                figures.since_taken = ConnectionHealth {
                    round_trip_ms: health.round_trip_ms,
                    ..ConnectionHealth::default()
                };
                Acted::new(*uuid, ClientAction::Connection(health))
            })
            .collect()
    }
}
