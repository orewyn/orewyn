//! Vanilla's advancements and those that plugins add
//! ([ADR i0610](../../../docs/adr/i0610-plugins-add-advancements.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

#[cfg(feature = "java")]
use crate::edge::encodable_text;
use crate::model::item::ItemData;
use crate::vanilla::progress::catalogue::Source;
use crate::vanilla::progress::{Catalogue, Error, Id};

/// The longest JSON of one advancement, in bytes.
const MAX_JSON: usize = 64 * 1024;
/// The most advancements that one plugin keeps.
const MAX_ADDED: usize = 1024;

/// A build without the Java edge has no client to send text to.
#[cfg(not(feature = "java"))]
const fn encodable_text(_: &Value) -> bool {
    true
}

pub(super) struct Book {
    source: Source,
    items: Arc<ItemData>,
    /// Goes up with each change, so that a player costs one load to see none.
    version: AtomicU64,
    state: Mutex<State>,
}

struct State {
    /// By advancement, then plugin. The plugin whose ID sorts last wins.
    added: BTreeMap<Id, BTreeMap<String, Value>>,
    built: Arc<Catalogue>,
    built_at: u64,
}

impl Book {
    pub(super) fn new(source: Source, items: Arc<ItemData>) -> Result<Self, Error> {
        let built = Arc::new(source.catalogue([])?);
        Ok(Self {
            source,
            items,
            version: AtomicU64::new(0),
            state: Mutex::new(State {
                added: BTreeMap::new(),
                built,
                built_at: 0,
            }),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    /// The catalogue of all that is added now, with its version. It is built here, on the
    /// first use after a change, so that a plugin that adds many costs one build.
    pub(super) fn current(&self) -> (u64, Arc<Catalogue>) {
        let mut state = self.state();
        let version = self.version();
        if state.built_at != version {
            let added = state.added.iter();
            let added = added.filter_map(|(id, by)| Some((id, by.values().next_back()?)));
            // ponytail: the whole catalogue is built again, inside the first tick that needs it
            // after a change. Upgrade path: build it on a worker and swap it in.
            match self.source.catalogue(added) {
                Ok(built) => state.built = Arc::new(built),
                Err(e) => tracing::error!("the advancements of the plugins were not added: {e}"),
            }
            state.built_at = version;
        }
        (version, Arc::clone(&state.built))
    }

    pub(super) fn add(&self, plugin: &str, id: &str, json: &str) -> Result<(), String> {
        if json.len() > MAX_JSON {
            return Err(format!("the JSON is over {MAX_JSON} bytes"));
        }
        let id = Id::parse(id).map_err(|e| e.to_string())?;
        if id.as_str().starts_with("minecraft:") || self.source.has(&id) {
            return Err(format!("{id}: the namespace `minecraft` is vanilla's"));
        }
        let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        self.source.check(&id, &value).map_err(|e| e.to_string())?;
        self.check_display(&id, &value)?;
        let mut state = self.state();
        let kept = state.added.values().filter(|by| by.contains_key(plugin));
        let had = state.added.get(&id).and_then(|by| by.get(plugin));
        if had == Some(&value) {
            return Ok(());
        }
        if had.is_none() && kept.count() >= MAX_ADDED {
            return Err(format!("a plugin keeps at most {MAX_ADDED} advancements"));
        }
        let by = state.added.entry(id).or_default();
        by.insert(plugin.to_owned(), value);
        self.version.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// What a client cannot be shown is refused, so that it is not disconnected by it.
    fn check_display(&self, id: &Id, value: &Value) -> Result<(), String> {
        let Some(display) = value.get("display") else {
            return Ok(());
        };
        let icon = display.pointer("/icon/id").and_then(Value::as_str);
        if icon.and_then(|i| self.items.table.get(i)).is_none() {
            return Err(format!("{id}: the icon is not an item"));
        }
        for key in ["title", "description"] {
            if !display.get(key).is_some_and(encodable_text) {
                return Err(format!("{id}: `{key}` is not a text component"));
            }
        }
        Ok(())
    }

    pub(super) fn forget(&self, plugin: &str) {
        let mut state = self.state();
        let mut changed = false;
        state.added.retain(|_, by| {
            changed |= by.remove(plugin).is_some();
            !by.is_empty()
        });
        if changed {
            self.version.fetch_add(1, Ordering::Release);
        }
    }
}
