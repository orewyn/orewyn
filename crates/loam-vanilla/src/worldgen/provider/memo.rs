//! Values that are the same whichever worker makes them, made once and shared by the workers.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

type Cell<V> = Arc<Slot<V>>;

struct Slot<V> {
    /// Whether a worker has started to make the value.
    started: AtomicBool,
    value: OnceLock<Result<Arc<V>, String>>,
}

impl<V> Default for Slot<V> {
    fn default() -> Self {
        Self {
            started: AtomicBool::new(false),
            value: OnceLock::new(),
        }
    }
}

struct Inner<K, V> {
    cells: BTreeMap<K, Cell<V>>,
    /// The keys, oldest first.
    order: VecDeque<K>,
}

/// Where a value stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum State {
    Missing,
    /// A worker is making it: asking for it waits.
    Making,
    Made,
}

/// At most `most` values by key; the oldest goes first.
pub(super) struct Memo<K, V> {
    most: usize,
    made: AtomicU64,
    inner: Mutex<Inner<K, V>>,
}

impl<K: Ord + Copy, V> Memo<K, V> {
    pub(super) fn new(most: usize) -> Self {
        Self {
            most,
            made: AtomicU64::new(0),
            inner: Mutex::new(Inner {
                cells: BTreeMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    /// How many values have been made.
    pub(super) fn made(&self) -> u64 {
        self.made.load(Ordering::Relaxed)
    }

    /// Where the value of `key` stands, to choose what to make next. It may be out of date
    /// by the time the caller acts on it, which costs a wait and nothing else.
    pub(super) fn state(&self, key: &K) -> State {
        let inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        match inner.cells.get(key) {
            Some(slot) if slot.value.get().is_some() => State::Made,
            Some(slot) if slot.started.load(Ordering::Relaxed) => State::Making,
            _ => State::Missing,
        }
    }

    fn cell(&self, key: K) -> Cell<V> {
        let mut inner = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(cell) = inner.cells.get(&key) {
            return Arc::clone(cell);
        }
        let cell = Cell::default();
        inner.cells.insert(key, Arc::clone(&cell));
        inner.order.push_back(key);
        while inner.order.len() > self.most {
            if let Some(old) = inner.order.pop_front() {
                inner.cells.remove(&old);
            }
        }
        cell
    }

    /// The value of `key`, made by `make` if no worker has it. A worker that asks while another
    /// makes it waits. `make` may ask for other keys, as long as no chain of such asks comes
    /// back to a key in it; then no two workers wait for each other.
    ///
    /// # Errors
    /// What `make` returned, also to everyone who asks later: it depends only on the key.
    pub(super) fn get_or_make(
        &self,
        key: K,
        make: impl FnOnce() -> Result<V, String>,
    ) -> Result<Arc<V>, String> {
        let cell = self.cell(key);
        cell.value
            .get_or_init(|| {
                cell.started.store(true, Ordering::Relaxed);
                self.made.fetch_add(1, Ordering::Relaxed);
                make().map(Arc::new)
            })
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::Memo;

    #[test]
    fn a_value_is_made_once_until_it_is_dropped() {
        let memo = Memo::new(2);
        for key in [1, 2, 1, 2] {
            assert_eq!(
                memo.get_or_make(key, || Ok(key * 10)).as_deref(),
                Ok(&(key * 10))
            );
        }
        assert_eq!(memo.made(), 2);
        for key in [3, 1] {
            assert!(memo.get_or_make(key, || Ok(0)).is_ok());
        }
        assert_eq!(memo.made(), 4);
    }
}
