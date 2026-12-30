//! The recipes with the edits of plugins, which `host:recipes` makes
//! ([ADR-0344](../../../../../docs/adr/ADR-0344-plugins-edit-recipes.md)). An edit is checked
//! when it is made, and the recipes are read again once for all edits of a tick. A plugin also
//! turns on whole kinds of vanilla recipes
//! ([ADR-0709](../../../../../docs/adr/ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md)).

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use crate::model::item::ContainerFormat;
use crate::model::item::{ItemTable, RecipeEdits, Recipes, StationFiles};
use crate::storage::anvil::VanillaContainers;
use orewyn_datapack::Content;
use serde_json::Value;

use super::{Tags, load};

pub(super) mod check;
mod kind;

pub(super) use kind::Kind;

/// The longest JSON of one recipe, in bytes.
const MAX_JSON: usize = 16 * 1024;
/// The most edits that one plugin keeps.
const MAX_EDITS: usize = 1024;

/// The edits of one plugin, or what the edits of every plugin come to.
#[derive(Debug, Default)]
pub(super) struct Changes {
    /// The kinds of vanilla recipes that a plugin turned on.
    pub(super) kinds: BTreeSet<Kind>,
    /// The recipes of vanilla and of the packs that are gone.
    pub(super) removed: BTreeSet<String>,
    /// The new recipes by ID.
    pub(super) added: BTreeMap<String, Value>,
}

#[derive(Debug, Default)]
struct State {
    /// By plugin ID: of two that add one recipe, the one that sorts last wins.
    plugins: BTreeMap<String, Changes>,
    changed: bool,
}

/// [`RecipeEdits`] over the data of one instance.
#[derive(Debug)]
pub(super) struct Editor {
    /// Whether vanilla's recipes are under the edits.
    vanilla: bool,
    stations: StationFiles,
    items: ItemTable,
    content: RwLock<Arc<Content>>,
    state: Mutex<State>,
}

impl Editor {
    pub(super) fn new(
        vanilla: bool,
        stations: StationFiles,
        items: ItemTable,
        content: Arc<Content>,
    ) -> Arc<Self> {
        Arc::new(Self {
            vanilla,
            stations,
            items,
            content: RwLock::new(content),
            state: Mutex::default(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The content that the recipes are built from now.
    fn content(&self) -> Arc<Content> {
        Arc::clone(&self.content.read().unwrap_or_else(PoisonError::into_inner))
    }

    fn edit(
        &self,
        plugin: &str,
        id: &str,
        change: impl FnOnce(&mut Changes) -> bool,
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
        let content = self.content();
        let tags = Tags {
            all: &content.tags,
            registry: "item",
        };
        check::recipe(&self.items, &tags, &recipe).map_err(|e| format!("{id}: {e:#}"))?;
        self.edit(plugin, id, |own| {
            own.added.insert(id.to_owned(), recipe.clone()) != Some(recipe)
        })
    }

    fn remove(&self, plugin: &str, id: &str) -> Result<(), String> {
        check::id(id)?;
        if !self.content().recipes.contains_key(id) {
            return Err(format!("there is no recipe `{id}`"));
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

    fn reload(&self, content: Arc<dyn Any + Send + Sync>) {
        // Only the content of a reload comes here.
        let Ok(content) = content.downcast::<Content>() else {
            return;
        };
        *self.content.write().unwrap_or_else(PoisonError::into_inner) = content;
        self.state().changed = true;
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
        // ponytail: builds every recipe again, in the tick. Upgrade path: keep the built ones,
        // or a rate limit, if a plugin edits recipes during play.
        let format: Arc<dyn ContainerFormat> = Arc::new(VanillaContainers);
        load::recipes(
            self.vanilla,
            &self.stations,
            &self.items,
            &self.content(),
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
