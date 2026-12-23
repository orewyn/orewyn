//! The tables of one instance with the edits of its plugins.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use orewyn_world::loot::{LootBook, Refused};
use serde_json::{Value, json};

use crate::loot::context::LootContext;
use crate::loot::item::{Id, id};
use crate::loot::tables::LootTables;
use crate::worldgen::random::LegacyRandom;

/// The longest JSON of one edit, in bytes.
const MAX_JSON: usize = 64 * 1024;
/// The most edits that one plugin keeps.
const MAX_EDITS: usize = 1024;

/// What one plugin changes in one table.
#[derive(Debug, Default)]
struct Edit {
    whole: Option<Value>,
    /// By pool name, so a pool added again replaces itself.
    pools: BTreeMap<String, Value>,
}

/// A [`LootBook`] over vanilla's tables. It reads them on the first use.
#[derive(Debug)]
pub struct Book {
    dir: PathBuf,
    state: Mutex<Option<State>>,
}

#[derive(Debug)]
struct State {
    tables: LootTables,
    /// By table, then plugin. The order of the plugin IDs is the order of the
    /// pools, and the last plugin's whole table wins.
    // ponytail: plugin ID order; follow `events.rank` when two plugins need another one.
    edits: BTreeMap<Id, BTreeMap<String, Edit>>,
}

impl Book {
    /// The tables of `vanilla_dir`, which is `data/vanilla/<version>`.
    #[must_use]
    pub fn new(vanilla_dir: PathBuf) -> Self {
        Self {
            dir: vanilla_dir,
            state: Mutex::default(),
        }
    }

    fn with<T>(&self, call: impl FnOnce(&mut State) -> Result<T, Refused>) -> Result<T, Refused> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.is_none() {
            let tables = LootTables::load(&self.dir).map_err(|e| e.to_string())?;
            *state = Some(State {
                tables,
                edits: BTreeMap::new(),
            });
        }
        state
            .as_mut()
            .map_or_else(|| Err("the loot tables are not loaded".to_owned()), call)
    }

    fn vanilla_json(&self, table: &str) -> Result<Option<Value>, Refused> {
        let table = id(table);
        let (space, path) = table.split_once(':').unwrap_or_default();
        // Only plain names: the ID becomes a file path.
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
        };
        if space != "minecraft" || !path.split('/').all(plain) {
            return Ok(None);
        }
        let file = self.dir.join("data/minecraft/loot_table");
        let file = file.join(format!("{path}.json"));
        match std::fs::read(&file) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|e| format!("{table}: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{table}: {e}")),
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
        let vanilla = self.vanilla_json(&table)?;
        self.with(|state| {
            let count = state
                .edits
                .values()
                .filter_map(|by| by.get(plugin))
                .map(|e| e.pools.len() + usize::from(e.whole.is_some()))
                .sum::<usize>();
            let by = state.edits.entry(Id::clone(&table)).or_default();
            let before = by.remove(plugin);
            let mut edit = Edit {
                whole: before.as_ref().and_then(|e| e.whole.clone()),
                pools: before.as_ref().map(|e| e.pools.clone()).unwrap_or_default(),
            };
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

/// Puts the table that vanilla's JSON and the edits give into `tables`.
fn rebuild(
    tables: &mut LootTables,
    table: &Id,
    vanilla: Option<&Value>,
    edits: &BTreeMap<String, Edit>,
) -> Result<(), Refused> {
    let whole = edits.values().rev().find_map(|e| e.whole.as_ref());
    let Some(mut json) = whole.or(vanilla).cloned() else {
        if edits.values().any(|e| !e.pools.is_empty()) {
            return Err(format!("there is no loot table `{table}`"));
        }
        tables.remove(table);
        return Ok(());
    };
    let added: Vec<&Value> = edits.values().flat_map(|e| e.pools.values()).collect();
    if !added.is_empty() {
        let Some(map) = json.as_object_mut() else {
            return Err(format!("{table}: a table is a JSON object"));
        };
        let pools = map.entry("pools").or_insert_with(|| json!([]));
        let Some(pools) = pools.as_array_mut() else {
            return Err(format!("{table}: `pools` is not a list"));
        };
        pools.extend(added.into_iter().cloned());
    }
    tables.put(table, &json).map_err(|e| e.to_string())
}

fn parse(json: &str) -> Result<Value, Refused> {
    if json.len() > MAX_JSON {
        return Err(format!("the JSON is over {MAX_JSON} bytes"));
    }
    serde_json::from_str(json).map_err(|e| e.to_string())
}

impl LootBook for Book {
    fn load(&self) -> Result<(), Refused> {
        self.with(|_| Ok(()))
    }

    fn vanilla(&self, table: &str) -> Result<String, Refused> {
        self.vanilla_json(table)?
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

    fn roll(&self, table: &str, seed: i64) -> Result<String, Refused> {
        self.with(|state| {
            let name = id(table);
            let table = state
                .tables
                .get(&name)
                .ok_or_else(|| format!("there is no loot table `{name}`"))?;
            let mut out = Vec::new();
            let context = LootContext::default();
            let mut random = LegacyRandom::new(seed);
            state
                .tables
                .roller()
                .roll(table, &context, &mut random, &mut out);
            let mut lines = String::new();
            for stack in out {
                let stack = stack.to_json();
                let components = stack
                    .get("components")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let item = stack.get("id").and_then(Value::as_str).unwrap_or_default();
                let count = stack.get("count").and_then(Value::as_i64).unwrap_or(0);
                // Writing to a `String` cannot fail.
                let _ = writeln!(lines, "{item}\t{count}\t{components}");
            }
            Ok(lines)
        })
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
            let vanilla = self.vanilla_json(&table).ok().flatten();
            let Some(by) = state.edits.get(&table) else {
                continue;
            };
            if rebuild(&mut state.tables, &table, vanilla.as_ref(), by).is_err() {
                // What is left no longer builds (it named a table of the plugin that
                // left), so the table goes back to vanilla.
                let empty = BTreeMap::new();
                let _ = rebuild(&mut state.tables, &table, vanilla.as_ref(), &empty);
            }
        }
    }
}
