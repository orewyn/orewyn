//! The inbox of the plugins that can reach each other through contracts. Its letters run one
//! after another on the threads of the plugins
//! ([ADR-0790](../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).

use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use crate::kernel::replay::clock;
use crate::kernel::tick::beside::Beside;

type Letter = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct Inbox {
    letters: VecDeque<(u64, Letter)>,
    /// The letter that runs now.
    running: Option<u64>,
    /// Whether a thread is taking the letters.
    draining: bool,
    /// The letter that ran when the tick stopped waiting, until it ends.
    stalled: Option<u64>,
    posted: u64,
}

/// One lane of plugins.
#[derive(Default)]
pub(crate) struct Lane(Mutex<Inbox>);

/// The answer of a posted letter, to wait for.
pub(crate) struct Ticket<R> {
    lane: Arc<Lane>,
    id: u64,
    answer: Receiver<R>,
}

impl Lane {
    fn inbox(&self) -> MutexGuard<'_, Inbox> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a call that the tick gave up still runs.
    pub(crate) fn stalled(&self) -> bool {
        self.inbox().stalled.is_some()
    }

    /// Puts `work` at the end of the inbox.
    pub(crate) fn post<R: Send + 'static>(
        self: &Arc<Self>,
        threads: &Beside,
        work: impl FnOnce() -> R + Send + 'static,
    ) -> Ticket<R> {
        let (tx, answer) = sync_channel(1);
        let letter: Letter = Box::new(move || {
            // Nobody listens when the tick gave the call up.
            let _ = tx.send(work());
        });
        let (id, idle) = {
            let mut inbox = self.inbox();
            inbox.posted += 1;
            let id = inbox.posted;
            inbox.letters.push_back((id, letter));
            (id, !std::mem::replace(&mut inbox.draining, true))
        };
        if idle {
            let lane = Arc::clone(self);
            threads.run(move || lane.drain());
        }
        Ticket {
            lane: Arc::clone(self),
            id,
            answer,
        }
    }

    /// Runs the letters until none is left.
    fn drain(&self) {
        loop {
            let (id, letter) = {
                let mut inbox = self.inbox();
                let Some((id, letter)) = inbox.letters.pop_front() else {
                    inbox.draining = false;
                    return;
                };
                inbox.running = Some(id);
                (id, letter)
            };
            letter();
            let mut inbox = self.inbox();
            inbox.running = None;
            if inbox.stalled == Some(id) {
                inbox.stalled = None;
            }
        }
    }

    /// Takes a letter out of the inbox. What runs meanwhile stalls the lane until it ends.
    fn give_up(&self, id: u64) {
        let mut inbox = self.inbox();
        inbox.letters.retain(|(letter, _)| *letter != id);
        inbox.stalled = inbox.running.or(inbox.stalled);
    }
}

impl<R> Ticket<R> {
    /// Waits for the answer, at most `until`, the time in the inbox included. `None` when the
    /// time passed: the letter is taken out, or its answer is dropped.
    pub(crate) fn wait(self, until: Option<Instant>) -> Option<R> {
        let Some(until) = until else {
            return self.answer.recv().ok();
        };
        let left = until.saturating_duration_since(clock::now());
        let answer = self.answer.recv_timeout(left).ok();
        if answer.is_none() {
            self.lane.give_up(self.id);
        }
        answer
    }
}

/// A call that the kernel has sent.
pub(crate) enum Posted<R> {
    /// It ran at once, on this thread.
    Ran(R),
    /// It is in the inbox or runs, and the tick waits at most to the instant.
    Waits(Ticket<R>, Option<Instant>),
    /// It was not posted: the plugin's handler in the way had not ended.
    Late,
}

impl<R> Posted<R> {
    /// The answer, or `None` when the call is late.
    pub(crate) fn wait(self) -> Option<R> {
        match self {
            Self::Ran(answer) => Some(answer),
            Self::Waits(ticket, until) => ticket.wait(until),
            Self::Late => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;
    use crate::kernel::tick::beside::Kind;

    fn soon() -> Instant {
        clock::now() + Duration::from_millis(20)
    }

    #[test]
    fn a_late_letter_is_taken_out_and_the_lane_stalls_until_the_one_in_the_way_ends() {
        let threads = Beside::new(4, Kind::PLUGINS).unwrap();
        let lane = Arc::new(Lane::default());
        let (release, held) = channel::<()>();
        let (ran, runs) = channel();
        let slow = lane.post(&threads, move || held.recv());
        let behind = lane.post(&threads, move || ran.send(()));
        assert!(behind.wait(Some(soon())).is_none());
        assert!(lane.stalled());
        release.send(()).unwrap();
        assert!(slow.wait(None).is_some());
        // The letter that was taken out never runs, and the next one does.
        assert!(lane.post(&threads, || ()).wait(None).is_some());
        assert!(!lane.stalled());
        assert!(runs.try_recv().is_err());
    }
}
