//! Tables that depend only on the vanilla data, made once for the process.
//!
//! Each pool worker owns a generator ([ADR-0201](../../../docs/adr/ADR-0201-a-generator-copy-for-each-worker.md)),
//! and a generator used to read and keep its own copy of every table. The tables that never
//! change after they are read are shared here instead, so their memory does not grow with the
//! worker count ([ADR-0186](../../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// One value for each key, alive while somebody holds it.
///
/// The map is bounded by the keys in use: an entry whose value was dropped is removed by the
/// next call.
pub(crate) struct Shared<K, V>(Mutex<BTreeMap<K, Weak<V>>>);

impl<K: Ord + Clone, V> Shared<K, V> {
    /// An empty table.
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    /// The value of `key`, made by `make` if nobody holds one. `make` runs under the lock, so
    /// callers that arrive together wait for the first and share its value.
    pub(crate) fn get<E>(&self, key: &K, make: impl FnOnce() -> Result<V, E>) -> Result<Arc<V>, E> {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(value) = map.get(key).and_then(Weak::upgrade) {
            return Ok(value);
        }
        map.retain(|_, value| value.strong_count() > 0);
        let value = Arc::new(make()?);
        map.insert(key.clone(), Arc::downgrade(&value));
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::Shared;

    #[test]
    fn a_value_is_made_once_while_it_is_held_and_again_after() {
        let table: Shared<u8, String> = Shared::new();
        let mut count = 0;
        let next = |count: &mut u32| {
            *count += 1;
            Ok::<_, ()>(format!("value {count}"))
        };
        let first = table.get(&1, || next(&mut count)).unwrap();
        let second = table.get(&1, || next(&mut count)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&first, &second));
        let other = table.get(&2, || next(&mut count)).unwrap();
        assert_eq!((first.as_str(), other.as_str()), ("value 1", "value 2"));
        drop((first, second));
        assert_eq!(*table.get(&1, || next(&mut count)).unwrap(), "value 3");
    }

    #[test]
    fn a_failure_is_not_kept() {
        let table: Shared<u8, u8> = Shared::new();
        assert_eq!(table.get(&1, || Err("no")), Err("no"));
        assert_eq!(table.get(&1, || Ok::<_, &str>(7)).as_deref(), Ok(&7));
    }
}
