//! The recipes with the edits of plugins, which `host:recipes` makes
//! ([ADR-0344](../../../../../docs/adr/ADR-0344-plugins-edit-recipes.md)). An edit is checked
//! when it is made, and the recipes are read again once for all edits of a tick. A plugin also
//! turns on whole kinds of vanilla recipes
//! ([ADR-0709](../../../../../docs/adr/ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::model::item::ContainerFormat;
use crate::model::item::{ItemTable, RecipeEdits, Recipes};
use crate::storage::anvil::VanillaContainers;
use serde_json::Value;

use super::{Tags, load};

mod check;
mod kind;

pub(super) use kind::Kind;

/// The longest JSON of one recipe, in bytes.
const MAX_JSON: usize = 16 * 1024;
/// The most edits that one plugin keeps.
const MAX_EDITS: usize = 1024;

/// What the edits of every plugin come to.
#[derive(Debug, Default)]
pub(super) struct Changes {
    /// The kinds of vanilla recipes that a plugin turned on.
    pub(super) kinds: BTreeSet<Kind>,
    /// The vanilla recipes that are gone.
    pub(super) removed: BTreeSet<String>,
    /// The new recipes by ID.
    pub(super) added: BTreeMap<String, Value>,
}

/// The edits of one plugin.
#[derive(Debug, Default)]
struct Own {
    kinds: BTreeSet<Kind>,
    removed: BTreeSet<String>,
    added: BTreeMap<String, Value>,
}

#[derive(Debug, Default)]
struct State {
    /// By plugin ID: of two that add one recipe, the one that sorts last wins.
    plugins: BTreeMap<String, Own>,
    changed: bool,
}

/// [`RecipeEdits`] over the data of one instance.
#[derive(Debug)]
pub(super) struct Editor {
    /// Whether vanilla's recipes are under the edits.
    vanilla: bool,
    version: PathBuf,
    items: ItemTable,
    state: Mutex<State>,
}

impl Editor {
    pub(super) fn new(vanilla: bool, version: PathBuf, items: ItemTable) -> Arc<Self> {
        Arc::new(Self {
            vanilla,
            version,
            items,
            state: Mutex::default(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tags(&self) -> Tags {
        Tags {
            dir: self.version.join("data/minecraft/tags/item"),
        }
    }

    fn edit(
        &self,
        plugin: &str,
        id: &str,
        change: impl FnOnce(&mut Own) -> bool,
    ) -> Result<(), String> {
        let mut state = self.state();
        let own = state.plugins.entry(plugin.to_owned()).or_default();
        // An edit that is made again takes no room.
        let kept = own.added.contains_key(id) || own.removed.contains(id);
        if !kept && own.removed.len() + own.added.len() >= MAX_EDITS {
            return Err(format!("a plugin keeps at most {MAX_EDITS} recipe edits"));
        }
        if change(own) {
            state.changed = true;
        }
        Ok(())
    }
}

impl RecipeEdits for Editor {
    fn add(&self, plugin: &str, id: &str, json: &str) -> Result<(), String> {
        check::id(id)?;
        if json.len() > MAX_JSON {
            return Err(format!("the JSON is over {MAX_JSON} bytes"));
        }
        let recipe: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        check::recipe(&self.items, &self.tags(), &recipe).map_err(|e| format!("{id}: {e:#}"))?;
        self.edit(plugin, id, |own| {
            own.added.insert(id.to_owned(), recipe.clone()) != Some(recipe)
        })
    }

    fn remove(&self, plugin: &str, id: &str) -> Result<(), String> {
        check::id(id)?;
        let known = id.strip_prefix("minecraft:").is_some_and(|name| {
            let file = self.version.join("data/minecraft/recipe");
            !name.contains('/') && file.join(format!("{name}.json")).is_file()
        });
        if !known {
            return Err(format!("there is no vanilla recipe `{id}`"));
        }
        self.edit(plugin, id, |own| own.removed.insert(id.to_owned()))
    }

    fn turn_on_vanilla(&self, plugin: &str, kind: &str) -> Result<(), String> {
        let kind = Kind::named(kind)?;
        // With vanilla's recipes on there is nothing to read again.
        if !self.vanilla {
            let mut state = self.state();
            let own = state.plugins.entry(plugin.to_owned()).or_default();
            if own.kinds.insert(kind) {
                state.changed = true;
            }
        }
        Ok(())
    }

    fn forget(&self, plugin: &str) {
        let mut state = self.state();
        if state.plugins.remove(plugin).is_some() {
            state.changed = true;
        }
    }

    fn take(&self) -> Option<Recipes> {
        let mut state = self.state();
        if !std::mem::take(&mut state.changed) {
            return None;
        }
        let mut changes = Changes::default();
        for own in state.plugins.values() {
            changes.kinds.extend(&own.kinds);
            changes.removed.extend(own.removed.iter().cloned());
            changes.added.extend(own.added.clone());
        }
        drop(state);
        // ponytail: reads every recipe file again, in the tick. Upgrade path: keep the parsed
        // JSON, or a rate limit, if a plugin edits recipes during play.
        let format: Arc<dyn ContainerFormat> = Arc::new(VanillaContainers);
        load::recipes(
            self.vanilla,
            &self.version,
            &self.items,
            &self.tags(),
            &format,
            &changes,
        )
        .map_err(|e| {
            tracing::error!(
                exception.message = %format_args!("{e:#}"),
                "the recipes were not read again");
        })
        .ok()
    }
}

#[cfg(test)]
mod tests;
