//! The tables of one instance with the edits of its plugins.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_datapack::Content;
use orewyn_shared::world::loot::{
    AskedLoot, BlockExperience, BlockLoot, ContainerLoot, EntityLoot, FishingLoot, LootBook,
    LootStack, Named, Refused,
};
use serde_json::Value;

use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::random::RandomSequences;
use crate::vanilla::loot::tables::LootTables;

mod anvil;
mod asked;
mod entity;
mod named;
mod parse;
mod rebuild;
mod rolls;
mod source;
mod table;

use parse::parse;
use rebuild::rebuild;

/// The longest JSON of one edit, in bytes.
const MAX_JSON: usize = 64 * 1024;
/// The most edits that one plugin keeps.
const MAX_EDITS: usize = 1024;

/// What one plugin changes in one table.
#[derive(Clone, Debug, Default)]
struct Edit {
    whole: Option<Value>,
    /// By pool name, so a pool added again replaces itself.
    pools: BTreeMap<String, Value>,
}

impl State {
    fn new(tables: LootTables) -> Self {
        Self {
            tables,
            edits: BTreeMap::new(),
            sequences: BTreeMap::new(),
            asked: BTreeMap::new(),
        }
    }

    /// Builds `table` again from what is under the edits.
    fn reapply(&mut self, dir: &std::path::Path, table: &Id) {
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

/// A [`LootBook`] over vanilla's tables. It reads them on the first use or at `load`.
#[derive(Debug)]
pub struct Book {
    dir: PathBuf,
    content: Option<Arc<Content>>,
    state: Mutex<Option<State>>,
}

#[derive(Debug)]
struct State {
    tables: LootTables,
    /// By table, then plugin. The order of the plugin IDs is the order of the
    /// pools, and the last plugin's whole table wins.
    // ponytail: plugin ID order; follow `events.rank` when two plugins need another one.
    edits: BTreeMap<Id, BTreeMap<String, Edit>>,
    /// The random sequences of each world.
    sequences: BTreeMap<String, RandomSequences>,
    /// Those of each plugin that asks for catches, by plugin and world. The tick never
    /// draws from them, so a call beside the tick moves nothing under it.
    asked: BTreeMap<(String, String), RandomSequences>,
}

impl Book {
    /// The tables of `vanilla_dir`, which is `data/vanilla/<version>`.
    #[must_use]
    pub fn new(vanilla_dir: PathBuf) -> Self {
        Self {
            dir: vanilla_dir,
            content: None,
            state: Mutex::default(),
        }
    }

    /// The same with the tags and recipes of `content` instead of vanilla's alone.
    #[must_use]
    pub fn with_content(mut self, content: Arc<Content>) -> Self {
        self.content = Some(content);
        self
    }

    fn with<T>(&self, call: impl FnOnce(&mut State) -> Result<T, Refused>) -> Result<T, Refused> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.is_none() {
            let tables = match &self.content {
                Some(content) => LootTables::load_with(&self.dir, content),
                None => LootTables::load(&self.dir),
            };
            let tables = tables.map_err(|e| e.to_string())?;
            *state = Some(State::new(tables));
        }
        state
            .as_mut()
            .map_or_else(|| Err("the loot tables are not loaded".to_owned()), call)
    }

    /// Reads the tables of `content` again, and gives what switches the book to them. The
    /// edits of the plugins stay on top.
    ///
    /// # Errors
    ///
    /// A table of the vanilla data cannot be read.
    pub fn reload(self: &Arc<Self>, content: &Content) -> Result<impl FnOnce() + use<>, Refused> {
        let tables = LootTables::load_with(&self.dir, content).map_err(|e| e.to_string())?;
        let book = Arc::clone(self);
        Ok(move || book.replace(tables))
    }

    fn replace(&self, tables: LootTables) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(state) = state.as_mut() else {
            *state = Some(State::new(tables));
            return;
        };
        state.tables = tables;
        let edited: Vec<Id> = state.edits.keys().map(Id::clone).collect();
        for table in edited {
            state.reapply(&self.dir, &table);
        }
    }

    /// Changes one plugin's edit of a table and rebuilds it. Nothing changes on
    /// an error.
    fn edit(
        &self,
        plugin: &str,
        table: &str,
        change: impl FnOnce(&mut Edit),
    ) -> Result<(), Refused> {
        let table = id(table);
        self.with(|state| {
            let vanilla = state.vanilla_json(&self.dir, &table)?;
            let count = state
                .edits
                .values()
                .filter_map(|by| by.get(plugin))
                .map(|e| e.pools.len() + usize::from(e.whole.is_some()))
                .sum::<usize>();
            let by = state.edits.entry(Id::clone(&table)).or_default();
            let before = by.remove(plugin);
            let mut edit = before.clone().unwrap_or_default();
            change(&mut edit);
            by.insert(plugin.to_owned(), edit);
            let result = if count >= MAX_EDITS {
                Err(format!("a plugin keeps at most {MAX_EDITS} loot edits"))
            } else {
                rebuild(&mut state.tables, &table, vanilla.as_ref(), by)
            };
            if result.is_err() {
                by.remove(plugin);
                if let Some(before) = before {
                    by.insert(plugin.to_owned(), before);
                }
            }
            result
        })
    }
}

impl LootBook for Book {
    fn load(&self) -> Result<(), Refused> {
        self.with(|_| Ok(()))
    }

    fn vanilla(&self, table: &str) -> Result<String, Refused> {
        self.with(|state| state.vanilla_json(&self.dir, table))?
            .map(|v| v.to_string())
            .ok_or_else(|| format!("there is no vanilla loot table `{}`", id(table)))
    }

    fn set(&self, plugin: &str, table: &str, json: &str) -> Result<(), Refused> {
        let value = parse(json)?;
        self.edit(plugin, table, |e| e.whole = Some(value))
    }

    fn add_pool(&self, plugin: &str, table: &str, name: &str, json: &str) -> Result<(), Refused> {
        let value = parse(json)?;
        self.edit(plugin, table, |e| {
            e.pools.insert(name.to_owned(), value);
        })
    }

    fn block_experience(&self, block: &str, props: &[(&str, &str)]) -> Option<BlockExperience> {
        super::experience::of(block, props)
    }

    fn reward(&self, world: &str, world_seed: i64, table: &str) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| state.reward(world, world_seed, table))
    }

    fn roll(&self, table: &str, seed: i64) -> Result<String, Refused> {
        self.with(|state| state.lines(table, seed))
    }

    fn roll_with(&self, loot: AskedLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| state.roll_with(loot))
    }

    fn offsets(&self, what: Named, name: &str) -> Result<Vec<[i32; 3]>, Refused> {
        self.with(|state| state.offsets(what, name))
    }

    fn test(&self, loot: AskedLoot<'_>) -> Result<bool, Refused> {
        self.with(|state| state.test(loot))
    }

    fn modify(&self, loot: AskedLoot<'_>, stacks: &[LootStack]) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| state.modify(loot, stacks))
    }

    fn fill(
        &self,
        loot: ContainerLoot<'_>,
        free: Vec<usize>,
    ) -> Result<Vec<(usize, LootStack)>, Refused> {
        self.with(|state| state.fill(loot, free))
    }

    fn block_drops(&self, loot: BlockLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| Ok(state.block_drops(loot)))
    }

    fn entity_drops(&self, loot: EntityLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| Ok(state.entity_drops(loot)))
    }

    fn fishing(&self, loot: FishingLoot<'_>) -> Result<Vec<LootStack>, Refused> {
        self.with(|state| state.fishing(loot))
    }

    fn forget(&self, plugin: &str) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(state) = state.as_mut() else {
            return;
        };
        let mut touched = BTreeSet::new();
        for (table, by) in &mut state.edits {
            if by.remove(plugin).is_some() {
                touched.insert(Id::clone(table));
            }
        }
        for table in touched {
            state.reapply(&self.dir, &table);
        }
    }
}
