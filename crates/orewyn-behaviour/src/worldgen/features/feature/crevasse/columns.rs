//! The set of columns a crevasse carves.

use std::collections::{BTreeMap, BTreeSet};

use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::registry::State;

/// Columns by `(x, z)`, in vanilla's carving order.
pub(super) type Columns = BTreeMap<(i32, i32), Column>;

/// One column of the trench.
#[derive(Clone, Copy)]
pub(super) struct Column {
    pub(super) surface: [i32; 3],
    /// The surface block before carving; it seals openings.
    pub(super) original: State,
    pub(super) depth: i32,
}

impl Column {
    pub(super) fn bottom(&self) -> i32 {
        self.surface[1] - self.depth
    }

    pub(super) fn contains(&self, y: i32) -> bool {
        (self.bottom()..=self.surface[1]).contains(&y)
    }
}

/// Whether a neighbouring column's surface is more than one block higher or lower.
fn steep(columns: &Columns, column: &Column) -> bool {
    Dir::HORIZONTAL.iter().any(|dir| {
        let next = dir.from(column.surface);
        columns
            .get(&(next[0], next[2]))
            .is_some_and(|n| column.surface[1].abs_diff(n.surface[1]) > 1)
    })
}

/// Keeps the gently sloping columns reachable from the origin; none if the origin is steep.
pub(super) fn keep_connected(columns: &mut Columns, origin: [i32; 3]) {
    let start = (origin[0], origin[2]);
    if columns.get(&start).is_none_or(|c| steep(columns, c)) {
        columns.clear();
        return;
    }
    let mut queue = vec![start];
    let mut seen = BTreeSet::from([start]);
    let mut index = 0;
    while index < queue.len() {
        let surface = columns[&queue[index]].surface;
        for dir in Dir::HORIZONTAL {
            let next = dir.from(surface);
            let key = (next[0], next[2]);
            let gentle = columns.get(&key).is_some_and(|n| !steep(columns, n));
            if gentle && seen.insert(key) {
                queue.push(key);
            }
        }
        index += 1;
    }
    columns.retain(|key, _| seen.contains(key));
}
