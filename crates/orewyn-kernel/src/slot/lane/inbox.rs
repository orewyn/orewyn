//! The order of the letters of one lane: the steps that [`Lane`](super::Lane) takes under
//! its lock. They have no threads and no clock, so that [`model`](super) can walk them.

use std::collections::VecDeque;

/// The letters that wait, and who runs them.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(super) struct Inbox<L> {
    letters: VecDeque<(u64, L)>,
    /// The letter that runs now.
    running: Option<u64>,
    /// Whether a thread is taking the letters.
    draining: bool,
    /// The letter that ran when the tick stopped waiting, until it ends.
    stalled: Option<u64>,
    posted: u64,
}

impl<L> Default for Inbox<L> {
    fn default() -> Self {
        Self {
            letters: VecDeque::new(),
            running: None,
            draining: false,
            stalled: None,
            posted: 0,
        }
    }
}

impl<L> Inbox<L> {
    /// Puts a letter at the end. Gives its ID, and whether the caller has to start a thread
    /// that takes the letters.
    pub(super) fn post(&mut self, letter: L) -> (u64, bool) {
        self.posted += 1;
        self.letters.push_back((self.posted, letter));
        (self.posted, !std::mem::replace(&mut self.draining, true))
    }

    /// The next letter to run. `None` when none is left: the thread then stops.
    pub(super) fn take(&mut self) -> Option<(u64, L)> {
        let next = self.letters.pop_front();
        match &next {
            Some((id, _)) => self.running = Some(*id),
            None => self.draining = false,
        }
        next
    }

    /// The letter `id` has ended.
    pub(super) fn finished(&mut self, id: u64) {
        self.running = None;
        if self.stalled == Some(id) {
            self.stalled = None;
        }
    }

    /// Takes a letter out. What runs meanwhile stalls the lane until it ends.
    pub(super) fn give_up(&mut self, id: u64) {
        self.letters.retain(|(letter, _)| *letter != id);
        self.stalled = self.running.or(self.stalled);
    }

    /// Whether a call that the tick gave up still runs.
    pub(super) fn stalled(&self) -> bool {
        self.stalled.is_some()
    }
}
