//! A map of bounded size, the oldest entry dropped first.

use std::collections::{BTreeMap, VecDeque};

/// At most `MOST` values by chunk position.
pub(super) struct Kept<V, const MOST: usize> {
    values: BTreeMap<(i32, i32), V>,
    /// The positions, oldest first.
    order: VecDeque<(i32, i32)>,
}

// Not derived: that would ask for `V: Default`.
impl<V, const MOST: usize> Default for Kept<V, MOST> {
    fn default() -> Self {
        Self {
            values: BTreeMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<V: Clone, const MOST: usize> Kept<V, MOST> {
    pub(super) fn get(&self, pos: (i32, i32)) -> Option<V> {
        self.values.get(&pos).cloned()
    }

    pub(super) fn insert(&mut self, pos: (i32, i32), value: V) {
        if self.values.insert(pos, value).is_none() {
            self.order.push_back(pos);
        }
        while self.order.len() > MOST {
            if let Some(oldest) = self.order.pop_front() {
                self.values.remove(&oldest);
            }
        }
    }
}
