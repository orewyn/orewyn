//! A thread beside the ticks that does the file work of players, so that no tick waits
//! for a disk ([ADR-3940](../../../../docs/adr/ADR-3940-players-are-saved-beside-the-ticks.md)).

use std::collections::{BTreeMap, VecDeque};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use crate::kernel::spawn_thread;

/// What the thread does with one entry.
type Work<K, V> = Box<dyn Fn(&K, &V) -> Result<(), String> + Send + Sync>;

/// The newest value asked for one key, until the thread has done it.
struct Entry<V> {
    value: Arc<V>,
    /// Counts the values, so that a newer one than the thread took is not dropped.
    version: u64,
    queued: bool,
    failed: bool,
}

struct State<K, V> {
    entries: BTreeMap<K, Entry<V>>,
    order: VecDeque<K>,
    busy: Option<K>,
    /// Failures that nobody has asked about yet.
    failures: u64,
    closed: bool,
}

struct Shared<K, V> {
    state: Mutex<State<K, V>>,
    changed: Condvar,
}

/// Work by key, done in the order asked. A newer value replaces one that still waits, so
/// the queue holds at most one entry for each key.
pub(super) struct Beside<K: Ord, V> {
    shared: Arc<Shared<K, V>>,
    thread: Option<JoinHandle<()>>,
}

impl<K, V> Shared<K, V> {
    fn lock(&self) -> MutexGuard<'_, State<K, V>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State<K, V>>) -> MutexGuard<'a, State<K, V>> {
        self.changed
            .wait(state)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl<K, V> Beside<K, V>
where
    K: Ord + Clone + Send + 'static,
    V: Send + Sync + 'static,
{
    /// Starts the thread `name`, which does `work` for each entry. An entry whose work
    /// fails is kept.
    pub(super) fn start(name: &str, work: Work<K, V>) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                entries: BTreeMap::new(),
                order: VecDeque::new(),
                busy: None,
                failures: 0,
                closed: false,
            }),
            changed: Condvar::new(),
        });
        let theirs = Arc::clone(&shared);
        let thread = spawn_thread(name, move || run(&theirs, &work))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Asks for `value` under `key`, after everything asked before.
    pub(super) fn put(&self, key: K, value: V) {
        self.add(key, value, false);
    }

    /// Asks for `value` before everything else, for a tick that will soon need it.
    pub(super) fn put_first(&self, key: K, value: V) {
        self.add(key, value, true);
    }

    fn add(&self, key: K, value: V, first: bool) {
        let mut state = self.shared.lock();
        let entry = state.entries.remove(&key);
        let (version, queued) = entry.map_or((0, false), |e| (e.version + 1, e.queued));
        let entry = Entry {
            value: Arc::new(value),
            version,
            queued: true,
            failed: false,
        };
        state.entries.insert(key.clone(), entry);
        if !queued {
            if first {
                state.order.push_front(key);
            } else {
                state.order.push_back(key);
            }
        }
        self.shared.changed.notify_all();
    }

    /// The value of `key` that is not done yet, or failed.
    pub(super) fn pending(&self, key: &K) -> Option<Arc<V>> {
        let state = self.shared.lock();
        state.entries.get(key).map(|e| Arc::clone(&e.value))
    }

    /// Waits until the thread is through with `key`.
    pub(super) fn wait(&self, key: &K) {
        let mut state = self.shared.lock();
        while state.busy.as_ref() == Some(key) || state.entries.get(key).is_some_and(|e| e.queued) {
            state = self.shared.wait(state);
        }
    }

    /// Asks again for what failed.
    pub(super) fn retry(&self) {
        let state = &mut *self.shared.lock();
        for (key, entry) in &mut state.entries {
            if entry.failed {
                entry.failed = false;
                entry.queued = true;
                state.order.push_back(key.clone());
            }
        }
        self.shared.changed.notify_all();
    }

    /// Tries what failed once more, and waits until nothing is left to try.
    pub(super) fn flush(&self) {
        self.retry();
        let mut state = self.shared.lock();
        while state.busy.is_some() || !state.order.is_empty() {
            state = self.shared.wait(state);
        }
    }

    /// The failures since the last call.
    pub(super) fn take_failures(&self) -> u64 {
        std::mem::take(&mut self.shared.lock().failures)
    }

    /// The keys whose last try failed.
    pub(super) fn failed(&self) -> Vec<K> {
        let state = self.shared.lock();
        let failed = state.entries.iter().filter(|(_, e)| e.failed);
        failed.map(|(k, _)| k.clone()).collect()
    }
}

impl<K: Ord, V> Drop for Beside<K, V> {
    fn drop(&mut self) {
        self.shared.lock().closed = true;
        self.shared.changed.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The thread: one entry at a time until the queue is closed and empty.
fn run<K: Ord + Clone, V>(shared: &Shared<K, V>, work: &Work<K, V>) {
    let mut state = shared.lock();
    loop {
        while state.order.is_empty() && !state.closed {
            state = shared.wait(state);
        }
        let Some(key) = state.order.pop_front() else {
            return;
        };
        let Some(entry) = state.entries.get_mut(&key) else {
            continue;
        };
        entry.queued = false;
        let (value, version) = (Arc::clone(&entry.value), entry.version);
        state.busy = Some(key.clone());
        drop(state);
        // A panic must not leave a stop waiting for ever.
        let done = catch_unwind(AssertUnwindSafe(|| work(&key, &value)));
        let done = done.unwrap_or_else(|_| Err("the write panicked".to_owned()));
        state = shared.lock();
        state.busy = None;
        state.failures += u64::from(done.is_err());
        let newest = state
            .entries
            .get(&key)
            .is_some_and(|e| e.version == version);
        if newest && done.is_ok() {
            state.entries.remove(&key);
        } else if newest && let Some(entry) = state.entries.get_mut(&key) {
            entry.failed = true;
        }
        shared.changed.notify_all();
    }
}

#[cfg(test)]
mod tests;
