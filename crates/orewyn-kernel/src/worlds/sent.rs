//! What plugins send while their handlers run, until the kernel takes it, and the signal
//! that says that something waits.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::thread::Thread;

use super::{Queue, Worlds, lock_err};
use crate::kernel::plugin::{Command, TickOutput, WriteColumn};

/// The most things that wait of one plugin, and the most bytes in them.
const MAX_WAITING: usize = 4096;
const MAX_WAITING_BYTES: usize = 16 << 20;

/// Something that a handler sent.
#[derive(Debug)]
pub enum Sent {
    /// New rows of a component of a query.
    Write(WriteColumn),
    /// An event that the plugin raised.
    Raise {
        /// The event ID.
        event: String,
        /// The payload.
        payload: Vec<u8>,
    },
}

impl Sent {
    fn bytes(&self) -> usize {
        match self {
            Self::Write(w) => w.data.len() + w.query.len() + w.component.len(),
            Self::Raise { event, payload } => event.len() + payload.len(),
        }
    }

    /// Adds this to what a call gave, so that one path applies both.
    pub(crate) fn add_to(self, out: &mut TickOutput) {
        match self {
            Self::Write(w) => out.writes.push(w),
            Self::Raise { event, payload } => {
                out.commands.push(Command::Raise { event, payload });
            }
        }
    }
}

/// What one plugin has waiting.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    list: Vec<Sent>,
    bytes: usize,
}

/// Says that changes wait, and wakes the kernel thread between two ticks.
#[derive(Debug, Default)]
pub(super) struct Signal {
    waiting: AtomicBool,
    reader: OnceLock<Thread>,
}

impl Signal {
    pub(super) fn raise(&self) {
        self.waiting.store(true, Ordering::Release);
        if let Some(reader) = self.reader.get() {
            reader.unpark();
        }
    }

    /// Called with the queue locked, by who takes from it.
    pub(super) fn set(&self, waiting: bool) {
        self.waiting.store(waiting, Ordering::Release);
    }
}

impl Queue {
    pub(super) fn anything_waits(&self) -> bool {
        !self.ops.is_empty() || !self.sent.is_empty()
    }
}

impl Worlds {
    /// Queues what a handler of `plugin` sends.
    ///
    /// # Errors
    ///
    /// Too much of the plugin waits already.
    pub fn send(&self, plugin: &str, sent: Sent) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let waiting = q.sent.entry(plugin.to_owned()).or_default();
        let bytes = waiting.bytes.saturating_add(sent.bytes());
        if waiting.list.len() >= MAX_WAITING || bytes > MAX_WAITING_BYTES {
            return Err("too much waits to be applied; send less in one tick".to_owned());
        }
        waiting.bytes = bytes;
        waiting.list.push(sent);
        q.signal.raise();
        Ok(())
    }

    /// Whether something waits to be taken: one read of a flag.
    pub(crate) fn has_waiting(&self) -> bool {
        self.signal.waiting.load(Ordering::Acquire)
    }

    /// Makes what is queued from now on unpark this thread.
    pub(crate) fn wake_this_thread(&self) {
        // The kernel has one thread.
        let _ = self.signal.reader.set(std::thread::current());
    }

    /// Lets what the tick that ended left in the queue wait for the next one, so that it
    /// is applied at a place that a replay has too. What arrives from now on wakes.
    pub(crate) fn settle_signal(&self) {
        if let Ok(q) = self.queue.lock() {
            q.signal.set(!q.sent.is_empty());
        }
    }

    /// Takes all that `plugin` has sent.
    pub(crate) fn take_sent(&self, plugin: &str) -> Vec<Sent> {
        if !self.has_waiting() {
            return Vec::new();
        }
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        let sent = q.sent.remove(plugin).unwrap_or_default().list;
        q.signal.set(q.anything_waits());
        sent
    }

    /// Takes up to `limit` of what each plugin has sent, in plugin-ID order. The rest waits.
    pub(crate) fn take_all_sent(&self, limit: usize) -> Vec<(String, Vec<Sent>)> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        let mut taken = Vec::new();
        let mut left = BTreeMap::new();
        for (plugin, mut waiting) in std::mem::take(&mut q.sent) {
            if waiting.list.len() > limit {
                let rest = waiting.list.split_off(limit);
                let bytes = rest.iter().map(Sent::bytes).sum();
                left.insert(plugin.clone(), Waiting { list: rest, bytes });
            }
            taken.push((plugin, waiting.list));
        }
        q.sent = left;
        q.signal.set(q.anything_waits());
        taken
    }

    /// The signal of a new queue, which the live worlds and their queue share.
    pub(super) fn with_signal(mut self) -> Self {
        let signal = Arc::clone(&self.signal);
        if let Some(q) = Arc::get_mut(&mut self.queue)
            && let Ok(q) = q.get_mut()
        {
            q.signal = signal;
        }
        self
    }
}
