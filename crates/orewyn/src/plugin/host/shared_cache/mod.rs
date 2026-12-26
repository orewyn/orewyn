//! The values that the copies of one plugin share
//! ([ADR-0596](../../../../docs/adr/ADR-0596-the-copies-of-a-plugin-share-a-cache.md)): at most
//! a number of bytes, the value used longest ago goes first, and claims so that two copies do
//! not compute one value.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The longest key.
pub(crate) const MAX_KEY: usize = 256;
/// What an entry counts beside its key and value, so that small values are bounded too.
const ENTRY: usize = 128;
/// The most claims that are remembered at once. A claim above them is still granted, so the
/// value is computed, and others do not wait for it.
const MAX_CLAIMS: usize = 4096;

/// One copy, as the holder of claims. A new one differs from all others.
pub(crate) fn next_holder() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Entry {
    value: Arc<[u8]>,
    /// When it was used last, as a key of `State::used`.
    at: u64,
}

#[derive(Default)]
struct State {
    entries: BTreeMap<Vec<u8>, Entry>,
    /// The keys, the one used longest ago first.
    used: BTreeMap<u64, Vec<u8>>,
    clock: u64,
    bytes: usize,
    /// Who computes each claimed key.
    claims: BTreeMap<Vec<u8>, u64>,
    /// The key that each waiting holder waits for.
    waiting: BTreeMap<u64, Vec<u8>>,
    /// How many values were put.
    #[cfg(test)]
    puts: u64,
}

impl State {
    fn get(&mut self, key: &[u8]) -> Option<Arc<[u8]>> {
        self.clock += 1;
        let entry = self.entries.get_mut(key)?;
        let old = std::mem::replace(&mut entry.at, self.clock);
        let value = Arc::clone(&entry.value);
        if let Some(key) = self.used.remove(&old) {
            self.used.insert(self.clock, key);
        }
        Some(value)
    }

    fn remove(&mut self, key: &[u8]) {
        if let Some(old) = self.entries.remove(key) {
            self.used.remove(&old.at);
            self.bytes -= size(key, &old.value);
        }
    }

    /// Whether `holder` waiting for `key` would wait for itself: the one that holds the claim
    /// waits, directly or through others, for a claim of `holder`.
    fn would_wait_for_itself(&self, holder: u64, key: &[u8]) -> bool {
        let mut next = self.claims.get(key);
        // Bounded: a chain without a cycle names each waiter once, and then its end.
        for _ in 0..self.waiting.len() + 2 {
            let Some(&other) = next else { return false };
            if other == holder {
                return true;
            }
            next = self.waiting.get(&other).and_then(|k| self.claims.get(k));
        }
        true
    }
}

fn size(key: &[u8], value: &[u8]) -> usize {
    ENTRY + 2 * key.len() + value.len()
}

/// The shared cache of one plugin.
pub(crate) struct SharedCache {
    most: usize,
    state: Mutex<State>,
    /// Wakes the waiters when a value arrives or a claim ends.
    changed: Condvar,
}

impl SharedCache {
    /// An empty cache of at most `mib` MiB.
    pub(crate) fn new(mib: u32) -> Self {
        Self {
            most: (mib as usize) << 20,
            state: Mutex::default(),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The value of `key`.
    pub(crate) fn get(&self, key: &[u8]) -> Option<Arc<[u8]>> {
        self.lock().get(key)
    }

    /// Whether `holder` has to compute the value of `key`: it is not there and no other copy
    /// computes it.
    pub(crate) fn claim(&self, holder: u64, key: &[u8]) -> bool {
        let mut state = self.lock();
        if state.entries.contains_key(key) {
            return false;
        }
        if let Some(&other) = state.claims.get(key) {
            return other == holder;
        }
        if state.claims.len() < MAX_CLAIMS {
            state.claims.insert(key.to_vec(), holder);
        }
        true
    }

    /// The value of `key`, after waiting at most `limit` for the copy that claimed it. `None`
    /// when nobody else computes it, when that copy waits for `holder`, or after `limit`.
    pub(crate) fn wait(&self, holder: u64, key: &[u8], limit: Duration) -> Option<Arc<[u8]>> {
        #[allow(
            clippy::disallowed_methods,
            reason = "ends a wait, after which the value is computed: it decides no output"
        )]
        let start = Instant::now();
        let mut state = self.lock();
        loop {
            if let Some(value) = state.get(key) {
                state.waiting.remove(&holder);
                return Some(value);
            }
            let left = limit.saturating_sub(start.elapsed());
            if !state.claims.contains_key(key)
                || left.is_zero()
                || state.would_wait_for_itself(holder, key)
            {
                state.waiting.remove(&holder);
                return None;
            }
            state.waiting.insert(holder, key.to_vec());
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    /// Keeps `value` for `key`, drops the values used longest ago until all fit, and ends the
    /// claim of the key.
    pub(crate) fn put(&self, key: &[u8], value: Vec<u8>) {
        let mut state = self.lock();
        #[cfg(test)]
        {
            state.puts += 1;
        }
        state.claims.remove(key);
        let added = size(key, &value);
        if added <= self.most {
            state.remove(key);
            while state.bytes + added > self.most {
                let Some((_, oldest)) = state.used.pop_first() else {
                    break;
                };
                state.remove(&oldest);
            }
            state.clock += 1;
            let at = state.clock;
            state.bytes += added;
            state.used.insert(at, key.to_vec());
            let value = value.into();
            state.entries.insert(key.to_vec(), Entry { value, at });
        }
        drop(state);
        self.changed.notify_all();
    }

    /// How many values the copies have put.
    #[cfg(test)]
    pub(crate) fn puts(&self) -> u64 {
        self.lock().puts
    }

    /// Ends every claim of `holder`, at the end of a call.
    pub(crate) fn release(&self, holder: u64) {
        let mut state = self.lock();
        let before = state.claims.len();
        state.claims.retain(|_, &mut h| h != holder);
        let ended = state.claims.len() != before;
        drop(state);
        if ended {
            self.changed.notify_all();
        }
    }
}

#[cfg(test)]
mod tests;
