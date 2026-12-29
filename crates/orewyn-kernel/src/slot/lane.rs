//! The inbox of the plugins that can reach each other through contracts. Its letters run one
//! after another on the threads of the plugins
//! ([ADR-0790](../../../../docs/adr/ADR-0790-plugins-run-on-threads-with-inboxes.md)).

use std::any::Any;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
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
    /// The panic of a letter, until a thread of the kernel takes it on.
    panic: Option<Box<dyn Any + Send>>,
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

    /// Goes on with the panic of a letter, if there was one, in the calling thread.
    fn resume(&self) {
        let panic = self.inbox().panic.take();
        if let Some(panic) = panic {
            resume_unwind(panic);
        }
    }

    /// Puts `work` at the end of the inbox.
    pub(crate) fn post<R: Send + 'static>(
        self: &Arc<Self>,
        threads: &Beside,
        work: impl FnOnce() -> R + Send + 'static,
    ) -> Ticket<R> {
        self.resume();
        let (tx, answer) = sync_channel(1);
        let lane = Arc::clone(self);
        let letter: Letter = Box::new(move || {
            // A panic left to this thread would end the process before the worlds are saved.
            // It is kept for the caller, or for the next call if the caller gave this one up:
            // the crash report of the panic hook can take longer than a deadline.
            match catch_unwind(AssertUnwindSafe(work)) {
                // Nobody listens when the tick gave the call up.
                Ok(done) => drop(tx.send(done)),
                Err(panic) => lane.inbox().panic = Some(panic),
            }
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
    /// time passed: the letter is taken out, or its answer is dropped. A panic of a letter of
    /// the lane goes on in this thread.
    pub(crate) fn wait(self, until: Option<Instant>) -> Option<R> {
        let answer = if let Some(until) = until {
            let left = until.saturating_duration_since(clock::now());
            let answer = self.answer.recv_timeout(left).ok();
            if answer.is_none() {
                self.lane.give_up(self.id);
            }
            answer
        } else {
            self.answer.recv().ok()
        };
        if answer.is_none() {
            self.lane.resume();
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

    #[test]
    fn a_panic_of_a_call_that_was_given_up_goes_on_with_the_next_call() {
        let threads = Beside::new(1, Kind::PLUGINS).unwrap();
        let lane = Arc::new(Lane::default());
        let (release, held) = channel::<()>();
        let (started, runs) = channel();
        let bomb = lane.post(&threads, move || -> () {
            let _ = (started.send(()), held.recv());
            resume_unwind(Box::new("late"))
        });
        runs.recv().unwrap();
        assert!(bomb.wait(Some(clock::now())).is_none());
        release.send(()).unwrap();
        while lane.stalled() {
            std::thread::yield_now();
        }
        let next = catch_unwind(AssertUnwindSafe(|| lane.post(&threads, || ())));
        assert_eq!(next.err().unwrap().downcast_ref(), Some(&"late"));
    }

    #[test]
    fn a_panic_of_a_letter_goes_on_in_the_thread_that_waits() {
        let threads = Beside::new(1, Kind::PLUGINS).unwrap();
        let lane = Arc::new(Lane::default());
        let bomb = lane.post(&threads, || -> () { resume_unwind(Box::new("bomb")) });
        let waited = catch_unwind(AssertUnwindSafe(|| bomb.wait(None)));
        assert_eq!(waited.unwrap_err().downcast_ref(), Some(&"bomb"));
        assert!(lane.post(&threads, || ()).wait(None).is_some());
    }
}
