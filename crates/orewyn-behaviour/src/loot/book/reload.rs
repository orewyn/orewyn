//! The tables under the edits, read again: after a reload of the data packs, and after a
//! plugin stops.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError};

use orewyn_datapack::Content;
use orewyn_shared::world::loot::Refused;

use super::rebuild::rebuild;
use super::{Book, State};
use crate::vanilla::loot::environment::Environment;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::tables::LootTables;

impl State {
    pub(super) fn new(tables: LootTables, environment: Arc<Environment>) -> Self {
        Self {
            tables,
            environment,
            edits: BTreeMap::new(),
            sequences: BTreeMap::new(),
            asked: BTreeMap::new(),
        }
    }

    /// Builds `table` again from what is under the edits.
    pub(super) fn reapply(&mut self, dir: &std::path::Path, table: &Id) {
        let vanilla = self.vanilla_json(dir, table).ok().flatten();
        let Some(by) = self.edits.get(table) else {
            return;
        };
        if rebuild(&mut self.tables, table, vanilla.as_ref(), by).is_err() {
            // What is left no longer builds (it named a table that left), so the table
            // goes back to what is under the edits.
            let empty = BTreeMap::new();
            let _ = rebuild(&mut self.tables, table, vanilla.as_ref(), &empty);
        }
    }
}

impl Book {
    /// The first read, with the content that the book was made with.
    pub(super) fn read(&self) -> Result<State, Refused> {
        match &self.content {
            Some(content) => self.open(content),
            None => self.open(&Content::vanilla(&self.dir).map_err(|e| e.to_string())?),
        }
    }

    /// Reads the tables of `content` again, and gives what switches the book to them. The
    /// edits of the plugins stay on top.
    ///
    /// # Errors
    ///
    /// A table of the vanilla data cannot be read.
    pub fn reload(self: &Arc<Self>, content: &Content) -> Result<impl FnOnce() + use<>, Refused> {
        let fresh = self.open(content)?;
        let book = Arc::clone(self);
        Ok(move || book.replace(fresh))
    }

    fn replace(&self, fresh: State) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(Ok(state)) = state.as_mut() else {
            *state = Some(Ok(fresh));
            return;
        };
        state.tables = fresh.tables;
        let edited: Vec<Id> = state.edits.keys().map(Id::clone).collect();
        for table in edited {
            state.reapply(&self.dir, &table);
        }
    }
}
