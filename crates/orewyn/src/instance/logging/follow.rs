//! The lines of the log, handed to the management clients that follow it
//! ([ADR-3747](../../../../../docs/adr/ADR-3747-follow-the-log-over-management.md)).
//!
//! The thread that logs only puts a line into the bounded queue of each
//! follower, or counts it as missed. The follower cleans it on its own task.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock, Weak};

use serde_json::Value;
use tokio::sync::mpsc;
use tracing::level_filters::LevelFilter;
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

mod line;

use line::Line;

/// Lines that wait for one follower. Further lines are missed.
const QUEUE: usize = 256;

/// The lines that a follower wants.
#[derive(Debug)]
pub(crate) struct Wanted {
    /// The lowest level.
    pub(crate) level: LevelFilter,
    /// Only the lines of this plugin and of the IDs below it.
    pub(crate) plugin: Option<String>,
}

impl Wanted {
    fn takes(&self, line: &Line) -> bool {
        line.level <= self.level
            && self.plugin.as_deref().is_none_or(|wanted| {
                let below = line.plugin().and_then(|p| p.strip_prefix(wanted));
                below.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
    }
}

/// What a follower shares with the threads that log.
struct Shared {
    wanted: RwLock<Option<Wanted>>,
    lines: mpsc::Sender<Arc<Line>>,
    missed: AtomicU64,
}

static FOLLOWERS: RwLock<Vec<Weak<Shared>>> = RwLock::new(Vec::new());

fn wanted(shared: &Shared) -> std::sync::RwLockReadGuard<'_, Option<Wanted>> {
    shared.wanted.read().unwrap_or_else(PoisonError::into_inner)
}

/// The output of the log that feeds the followers.
pub(super) struct Feed;

impl<S: Subscriber> Layer<S> for Feed {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        if QUIET.try_with(|()| ()).is_ok() {
            return;
        }
        let followers = FOLLOWERS.read().unwrap_or_else(PoisonError::into_inner);
        let level = *event.metadata().level();
        let mut line = None;
        for shared in followers.iter().filter_map(Weak::upgrade) {
            let filter = wanted(&shared);
            let Some(filter) = filter.as_ref().filter(|w| level <= w.level) else {
                continue;
            };
            let line = line.get_or_insert_with(|| Arc::new(Line::of(event)));
            if filter.takes(line) && shared.lines.try_send(Arc::clone(line)).is_err() {
                shared.missed.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

tokio::task_local! {
    static QUIET: ();
}

/// Runs `sending` without its log lines reaching a follower: a line about
/// sending a line would be sent, and so on for ever.
pub(crate) fn quietly<F: Future>(sending: F) -> impl Future<Output = F::Output> {
    QUIET.scope((), sending)
}

/// Starts and ends the following of one client.
#[derive(Clone, Default)]
pub(crate) struct Follow(Option<Arc<Shared>>);

impl Follow {
    /// Takes the lines that `filter` wants from now on, in place of those
    /// before. `false` when the log of this process has no followers to feed.
    pub(crate) fn start(&self, filter: Wanted) -> bool {
        let Some(shared) = self.0.as_ref().filter(|_| super::LEVELS.get().is_some()) else {
            return false;
        };
        *shared
            .wanted
            .write()
            .unwrap_or_else(PoisonError::into_inner) = Some(filter);
        true
    }

    /// Ends it. Says whether there was one.
    pub(crate) fn stop(&self) -> bool {
        self.0.as_ref().is_some_and(|shared| {
            shared.missed.store(0, Ordering::Relaxed);
            let mut filter = shared
                .wanted
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            filter.take().is_some()
        })
    }
}

/// What a follower is told.
pub(crate) enum Told {
    Line(Value),
    /// So many lines were missed, because the client read too slowly.
    Missed(u64),
}

/// The lines of one client.
pub(crate) struct Follower {
    shared: Arc<Shared>,
    lines: mpsc::Receiver<Arc<Line>>,
    /// Lines given since the last count of missed ones.
    given: usize,
}

impl Follower {
    pub(crate) fn new() -> Self {
        let (sender, lines) = mpsc::channel(QUEUE);
        let shared = Arc::new(Shared {
            wanted: RwLock::new(None),
            lines: sender,
            missed: AtomicU64::new(0),
        });
        FOLLOWERS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(&shared));
        Self {
            shared,
            lines,
            given: 0,
        }
    }

    pub(crate) fn handle(&self) -> Follow {
        Follow(Some(Arc::clone(&self.shared)))
    }

    /// The next thing to tell. Safe to cancel.
    pub(crate) async fn next(&mut self) -> Told {
        loop {
            // Once the queue is read empty, and now and then while it never is.
            if self.lines.is_empty() || self.given >= QUEUE {
                self.given = 0;
                let missed = self.shared.missed.swap(0, Ordering::Relaxed);
                if missed > 0 {
                    return Told::Missed(missed);
                }
            }
            let Some(line) = self.lines.recv().await else {
                // The sender is in `shared`, so the queue stays open.
                return std::future::pending().await;
            };
            self.given += 1;
            if wanted(&self.shared)
                .as_ref()
                .is_some_and(|w| w.takes(&line))
            {
                let addresses = super::ADDRESSES.load(Ordering::Relaxed);
                return Told::Line(line.clean(addresses));
            }
        }
    }
}

impl Drop for Follower {
    fn drop(&mut self) {
        let own = Arc::as_ptr(&self.shared);
        FOLLOWERS
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|other| !std::ptr::eq(other.as_ptr(), own));
    }
}
