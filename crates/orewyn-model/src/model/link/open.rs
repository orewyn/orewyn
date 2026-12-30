//! Makes the two ends of the channels, with the clock that both read the time from.

use std::sync::atomic::AtomicU64;
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use super::meter::Meters;
use super::shares::Shares;
use super::{ACTIONS_PER_PLAYER, Acts, Bell, EdgeEvents, EdgeLink, cookies};
use crate::clock::SharedClock;
use crate::model::window::Quiet;
use crate::telemetry::Instruments;

/// Makes both ends. `status_wait` is how long the edge waits for decisions.
#[must_use]
pub fn edge_channel(
    presence_capacity: usize,
    status_capacity: usize,
    status_wait: Duration,
) -> (EdgeLink, EdgeEvents) {
    let clock = SharedClock::default();
    edge_channel_on(clock, presence_capacity, status_capacity, status_wait)
}

/// As [`edge_channel`], with the clock of the instance, which both ends and the kernel
/// read the time from.
#[must_use]
pub fn edge_channel_on(
    clock: SharedClock,
    presence_capacity: usize,
    status_capacity: usize,
    status_wait: Duration,
) -> (EdgeLink, EdgeEvents) {
    let (presence_tx, presence_rx) = sync_channel(presence_capacity);
    let (status_tx, status_rx) = sync_channel(status_capacity);
    let (login_tx, login_rx) = sync_channel(status_capacity);
    let (actions_tx, actions_rx) =
        sync_channel(presence_capacity.saturating_mul(ACTIONS_PER_PLAYER));
    let said = cookies::Said::default();
    let bell = Bell::default();
    let meters = Meters::new(clock.clone());
    let acts = Arc::new(Acts {
        queued: AtomicU64::new(0),
        seen: AtomicU64::new(0),
        presence: AtomicU64::new(0),
        sent: AtomicU64::new(0),
        order: Mutex::new(()),
        shares: Shares::actions(),
        changes: Shares::changes(presence_capacity),
        status_full: Quiet::new(clock.clone()),
        login_full: Quiet::new(clock.clone()),
        clock,
        reader: OnceLock::new(),
        barriers: AtomicU64::new(0),
        ticking: tokio::sync::watch::Sender::default(),
        #[cfg(feature = "harness")]
        gone: Mutex::default(),
    });
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            login: login_tx,
            actions: actions_tx,
            status_wait,
            said: said.clone(),
            meters: meters.clone(),
            instruments: Instruments::default(),
            bell: Arc::clone(&bell),
            acts: Arc::clone(&acts),
            joins: Arc::default(),
            logins: Arc::default(),
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
            login: login_rx,
            actions: actions_rx,
            said,
            meters,
            bell,
            acts,
        },
    )
}

impl EdgeEvents {
    /// The clock of the instance.
    #[must_use]
    pub fn clock(&self) -> SharedClock {
        self.acts.clock.clone()
    }
}
