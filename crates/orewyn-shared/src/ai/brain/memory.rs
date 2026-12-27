//! The memory modules of one brain.

use alloc::collections::BTreeMap;

/// What a behaviour or an activity asks of a memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryStatus {
    /// The brain has the memory and it holds a value.
    Present,
    /// The brain has the memory and it holds nothing.
    Absent,
    /// The brain has the memory.
    Registered,
}

#[derive(Debug, Clone)]
struct Slot<V> {
    value: Option<V>,
    /// Ticks the value has left. `None` is for a value that does not expire.
    left: Option<i64>,
}

/// The memories of one brain. A memory that is not registered holds nothing: a write to it is
/// dropped, and every [`MemoryStatus`] of it is false.
#[derive(Debug, Clone)]
pub struct Memories<K, V> {
    slots: BTreeMap<K, Slot<V>>,
}

impl<K: Ord, V> Default for Memories<K, V> {
    fn default() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Copy, V> Memories<K, V> {
    /// Registers a memory.
    pub fn register(&mut self, key: K) {
        self.slots.entry(key).or_insert(Slot {
            value: None,
            left: None,
        });
    }

    /// The value of a memory.
    #[must_use]
    pub fn get(&self, key: K) -> Option<&V> {
        self.slots.get(&key)?.value.as_ref()
    }

    /// Whether the memory holds a value.
    #[must_use]
    pub fn has(&self, key: K) -> bool {
        self.get(key).is_some()
    }

    /// The ticks a value has left, if it expires.
    #[must_use]
    pub fn expires_in(&self, key: K) -> Option<i64> {
        self.slots.get(&key)?.left
    }

    /// Writes a value that stays.
    pub fn set(&mut self, key: K, value: V) {
        self.write(key, Some(value), None);
    }

    /// Writes a value that is forgotten after `ticks` ticks of the brain.
    pub fn set_for(&mut self, key: K, value: V, ticks: i64) {
        self.write(key, Some(value), Some(ticks));
    }

    /// Forgets the value of a memory.
    pub fn erase(&mut self, key: K) {
        self.write(key, None, None);
    }

    /// Whether the memory is as `status` asks.
    #[must_use]
    pub fn check(&self, key: K, status: MemoryStatus) -> bool {
        self.slots.get(&key).is_some_and(|slot| match status {
            MemoryStatus::Present => slot.value.is_some(),
            MemoryStatus::Absent => slot.value.is_none(),
            MemoryStatus::Registered => true,
        })
    }

    pub(crate) fn meets(&self, requires: &[(K, MemoryStatus)]) -> bool {
        requires
            .iter()
            .all(|(key, status)| self.check(*key, *status))
    }

    /// One tick of expiry, before the sensors.
    pub(crate) fn forget_outdated(&mut self) {
        for slot in self.slots.values_mut() {
            match slot.left {
                Some(left) if left <= 0 => {
                    slot.value = None;
                    slot.left = None;
                }
                Some(left) => slot.left = Some(left - 1),
                None => {}
            }
        }
    }

    fn write(&mut self, key: K, value: Option<V>, left: Option<i64>) {
        if let Some(slot) = self.slots.get_mut(&key) {
            // An empty slot never expires.
            slot.left = left.filter(|_| value.is_some());
            slot.value = value;
        }
    }
}
