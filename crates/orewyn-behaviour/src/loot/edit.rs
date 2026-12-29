//! Changing the tables of a [`LootTables`] after the load.

use serde_json::Value;

use crate::vanilla::loot::condition::Predicates;
use crate::vanilla::loot::entry::LootTable;
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::parse::Parser;
use crate::vanilla::loot::tables::{LootTables, no_cycle_at};

impl LootTables {
    /// Adds the table `name`, or replaces it, with `json`. On an error nothing
    /// changes.
    ///
    /// # Errors
    /// When the JSON uses something the engine does not implement, names an
    /// unknown table or item, or makes a table contain itself.
    pub fn put(&mut self, name: &str, json: &Value) -> Result<(), LootError> {
        let name = id(name);
        let (at, new) = match self.index.get(&name) {
            Some(at) => (*at, false),
            None => (self.slot_of(&name), true),
        };
        let table = match self.parse(&name, json) {
            Ok(table) => table,
            Err(e) => {
                if new {
                    self.index.remove(&name);
                }
                return Err(e);
            }
        };
        let old = self.tables.get_mut(at).map(|t| std::mem::replace(t, table));
        if let Err(e) = no_cycle_at(&self.tables, at) {
            if let (Some(old), Some(slot)) = (old, self.tables.get_mut(at)) {
                *slot = old;
            }
            if new {
                self.index.remove(&name);
            }
            return Err(e);
        }
        Ok(())
    }

    /// Takes away a table that [`Self::put`] added. Tables that name it get nothing
    /// from it.
    pub fn remove(&mut self, name: &str) {
        let Some(at) = self.index.remove(&id(name)) else {
            return;
        };
        if let Some(table) = self.tables.get_mut(at) {
            table.pools.clear();
            table.functions.clear();
        }
    }

    /// The position of a table that is not in the index: the one it had before
    /// it was removed, or a new empty one. Tables that named it keep working.
    fn slot_of(&mut self, name: &Id) -> usize {
        let at = self.tables.iter().position(|t| t.id == *name);
        let at = at.unwrap_or_else(|| {
            self.tables.push(LootTable::empty(Id::clone(name)));
            self.tables.len() - 1
        });
        self.index.insert(Id::clone(name), at);
        at
    }

    /// A table that is written out, which no name leads to. It may name the others.
    ///
    /// # Errors
    /// As [`Self::put`].
    pub(crate) fn written(&self, json: &Value) -> Result<LootTable, LootError> {
        self.parse(&Id::from("loot table"), json)
    }

    fn parse(&self, name: &Id, json: &Value) -> Result<LootTable, LootError> {
        let parser = Parser {
            predicates: Predicates::new(&self.library, &self.data),
            tables: &self.index,
            charged: false,
        };
        parser.table(name, json)
    }
}
