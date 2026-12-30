//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

mod barrier;
mod console;
mod cookies;
mod events;
mod listing;
mod login;
mod meter;
mod presence;
mod shares;
mod ticks;

pub use events::{EdgeEvent, LoginEvent, StatusEvent};
pub use meter::Meter;
use meter::Meters;
use shares::Shares;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::Thread;
use std::time::Duration;

use tokio::sync::{Notify, mpsc};

use crate::clock::SharedClock;
use crate::model::action::Acted;
use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::window::Quiet;
use crate::model::world::PlayerCommand;
use crate::telemetry::Instruments;
#[cfg(feature = "harness")]
use uuid::Uuid;

/// Commands the kernel may queue for one player before it drops the newest.
pub const COMMAND_QUEUE: usize = 256;

/// Queued client actions for each place in the presence queue. A client sends
/// about one a tick, so the queue holds a few ticks of a full instance.
const ACTIONS_PER_PLAYER: usize = 4;

/// The edge's end of the channels.
#[derive(Debug, Clone)]
pub struct EdgeLink {
    acts: Arc<Acts>,
    pub(crate) presence: SyncSender<EdgeEvent>,
    pub(crate) status: SyncSender<StatusEvent>,
    pub(crate) login: SyncSender<LoginEvent>,
    actions: SyncSender<(u64, Acted)>,
    status_wait: Duration,
    said: cookies::Said,
    meters: Meters,
    /// The instruments of the instance, for what happens at the edge.
    pub instruments: Instruments,
    pub(crate) bell: Bell,
    joins: Arc<AtomicU64>,
    logins: Arc<AtomicU64>,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
    login: Receiver<LoginEvent>,
    /// Each with the player events that were queued before it.
    actions: Receiver<(u64, Acted)>,
    said: cookies::Said,
    meters: Meters,
    bell: Bell,
    acts: Arc<Acts>,
}

impl EdgeEvents {
    /// The clock of the instance.
    #[must_use]
    pub fn clock(&self) -> SharedClock {
        self.acts.clock.clone()
    }
}

/// The actions that the edge has queued, for a reader that waits between its ticks.
#[derive(Debug)]
struct Acts {
    queued: AtomicU64,
    /// The count at the last drain that left none.
    seen: AtomicU64,
    /// The player events queued and not yet taken in.
    presence: AtomicU64,
    /// The player events ever queued: the place of the last one in its queue.
    sent: AtomicU64,
    /// Held while an event is queued and counted, so that `sent` is its place.
    order: Mutex<()>,
    shares: Shares,
    /// The places of client changes in the presence queue.
    changes: Shares,
    clock: SharedClock,
    /// The lines about a full status queue and a full login queue.
    status_full: Quiet,
    login_full: Quiet,
    reader: OnceLock<Thread>,
    barriers: AtomicU64,
    /// Counts where the ticks begin and end: odd while one runs.
    ticking: tokio::sync::watch::Sender<u64>,
    /// Who left and has not entered play since, for a test harness.
    #[cfg(feature = "harness")]
    gone: Mutex<std::collections::BTreeSet<Uuid>>,
}

/// Rung by the edge when it queues something, for a reader that does not tick.
type Bell = Arc<Notify>;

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

impl EdgeLink {
    /// The same channels, whose users record with `instruments`.
    #[must_use]
    pub fn measured(self, instruments: Instruments) -> Self {
        Self {
            instruments,
            ..self
        }
    }

    /// Tells the kernel that a player entered play. The edge reads what the
    /// kernel wants the client to show from the returned receiver.
    #[must_use]
    pub fn joined(
        &self,
        profile: PlayerProfile,
        connection: ConnectionInfo,
    ) -> mpsc::Receiver<PlayerCommand> {
        self.join_holding(COMMAND_QUEUE, profile, connection, None)
    }

    /// [`EdgeLink::joined`], with a command queue of `queue` commands and the
    /// `saved` player that the player store had.
    pub(super) fn join_holding(
        &self,
        queue: usize,
        profile: PlayerProfile,
        connection: ConnectionInfo,
        saved: Option<crate::model::player_data::SavedPlayer>,
    ) -> mpsc::Receiver<PlayerCommand> {
        let (commands, rx) = mpsc::channel(queue);
        #[cfg(feature = "harness")]
        let uuid_of_join = profile.uuid;
        self.presence_event(EdgeEvent::Joined {
            profile,
            connection,
            saved: saved.map(Box::new),
            commands,
        });
        #[cfg(feature = "harness")]
        self.acts.note_gone(uuid_of_join, false);
        // Counted after it is queued: who reads the count finds the join in the queue.
        self.joins.fetch_add(1, Ordering::SeqCst);
        rx
    }

    /// How many players the edge has told the kernel of, whether or not it has taken them.
    #[cfg(feature = "harness")]
    #[must_use]
    pub fn joins_queued(&self) -> u64 {
        self.joins.load(Ordering::SeqCst)
    }

    /// Tells the kernel what a player's client did, in packet order. The edge
    /// never blocks: a full queue drops the action, and so does a player who already has
    /// their share of the queue waiting. An action without an arrival time arrived now.
    pub fn acted(&self, mut acted: Acted) {
        acted.received.get_or_insert_with(|| self.acts.clock.now());
        if !self.acts.shares.take(acted.uuid) {
            tracing::debug!(
                user.id = %acted.uuid,
                "a player's share of the action queue is full; an action was dropped"
            );
            return;
        }
        self.queue_action(acted);
    }

    /// Queues an action as it is: a replayed one keeps its recorded arrival.
    pub(super) fn queue_action(&self, acted: Acted) {
        let after = self.acts.sent.load(Ordering::Acquire);
        if let Err(TrySendError::Full((_, refused))) = self.actions.try_send((after, acted)) {
            self.acts.shares.give_back([refused.uuid]);
            if self.acts.shares.tell_full() {
                tracing::warn!("the client action queue is full; actions are dropped");
            }
        }
        self.bell.notify_one();
        self.acts.queued.fetch_add(1, Ordering::Release);
        if let Some(reader) = self.acts.reader.get() {
            reader.unpark();
        }
    }
}
