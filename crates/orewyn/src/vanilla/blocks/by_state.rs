//! A row of a table for each block state, found once when the data is read: a table of Java classes
//! is compared by name then, and not on every call.

use crate::vanilla::worldgen::features::{State, StateRegistry};

/// No row for the block.
const NONE: u8 = u8::MAX;

/// The row of each state.
pub(crate) struct ByState(Vec<u8>);

impl ByState {
    /// Asks `row` once for each block, with its first state.
    pub fn new(states: &StateRegistry, row: impl Fn(State) -> Option<usize>) -> Self {
        let mut rows: Vec<u8> = Vec::with_capacity(states.len());
        let mut block = None;
        let mut found = NONE;
        for state in 0..states.len() {
            let state = State::try_from(state).unwrap_or(State::MAX);
            // The states of a block follow each other.
            let of = states.block_index(state);
            if block != Some(of) {
                block = Some(of);
                found = row(state)
                    .and_then(|i| u8::try_from(i).ok())
                    .unwrap_or(NONE);
            }
            rows.push(found);
        }
        Self(rows)
    }

    /// The row of a state; `None` for a block without one.
    pub fn row(&self, state: State) -> Option<usize> {
        let row = *self.0.get(state as usize)?;
        (row != NONE).then_some(usize::from(row))
    }
}
