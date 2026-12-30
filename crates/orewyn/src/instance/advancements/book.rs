//! The advancements of vanilla and the data packs, and those that plugins add
//! ([ADR-0392](../../../docs/adr/ADR-0392-plugins-add-advancements.md)).

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::Value;

use super::checks;
use crate::model::ListedAdvancement;
use crate::model::item::ItemData;
use crate::vanilla::progress::catalogue::Source;
use crate::vanilla::progress::{Catalogue, Error, Id};

/// The longest JSON of one advancement, in bytes.
const MAX_JSON: usize = 64 * 1024;
/// The most advancements that one plugin keeps outside the namespace `minecraft`. In it,
/// a plugin keeps as many as vanilla has.
const MAX_ADDED: usize = 1024;

pub(super) struct Book {
    items: Arc<ItemData>,
    /// Goes up with each change, so that a player costs one load to see none.
    version: AtomicU64,
    state: Mutex<State>,
}

struct State {
    source: Source,
    /// By advancement, then plugin. The plugin whose ID sorts last wins.
    added: BTreeMap<Id, BTreeMap<String, Value>>,
    built: Arc<Catalogue>,
    built_at: u64,
}

fn is_vanillas(id: &Id) -> bool {
    id.as_str().starts_with("minecraft:")
}

impl Book {
    pub(super) fn new(source: Source, items: Arc<ItemData>) -> Result<Self, Error> {
        let built = Arc::new(source.catalogue([])?);
        Ok(Self {
            items,
            version: AtomicU64::new(0),
            state: Mutex::new(State {
                source,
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
            // Under vanilla's names, the packs win: a plugin brings vanilla's tree, and a
            // pack changes that tree as it changes vanilla's.
            let added = added.filter(|(id, _)| !(is_vanillas(id) && state.source.packs_say(id)));
            let added = added.filter_map(|(id, by)| Some((id, by.values().next_back()?)));
            // Each was checked when it was added. A reload may have taken away a tag that
            // one names, and that one alone is left out.
            let added = added.filter(|&(id, value)| {
                let checked = state.source.check(id, value);
                if let Err(e) = &checked {
                    tracing::warn!(
                        minecraft.advancement.id = %id,
                        exception.message = %e,
                        "an advancement of a plugin is left out"
                    );
                }
                checked.is_ok()
            });
            // ponytail: the whole catalogue is built again, inside the first tick that needs it
            // after a change. Upgrade path: build it on a worker and swap it in.
            match state.source.catalogue(added) {
                Ok(built) => state.built = Arc::new(built),
                Err(e) => {
                    tracing::error!(
                        exception.message = %e,
                        "the advancements of the plugins were not added"
                    );
                }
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
        // Vanilla's names are free only when vanilla's advancements are off.
        let vanillas = is_vanillas(&id);
        let most = if vanillas {
            self.state().source.dropped()
        } else {
            MAX_ADDED
        };
        if most == 0 {
            return Err(format!("{id}: the namespace `minecraft` is vanilla's"));
        }
        let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut state = self.state();
        checks::readable(&state.source, &self.items, &id, &value)?;
        let kept = state.added.iter();
        let kept = kept.filter(|(id, by)| is_vanillas(id) == vanillas && by.contains_key(plugin));
        let had = state.added.get(&id).and_then(|by| by.get(plugin));
        if had == Some(&value) {
            return Ok(());
        }
        if had.is_none() && kept.count() >= most {
            let space = if vanillas { " of `minecraft`" } else { "" };
            return Err(format!("a plugin keeps at most {most} advancements{space}"));
        }
        let by = state.added.entry(id).or_default();
        by.insert(plugin.to_owned(), value);
        self.version.fetch_add(1, Ordering::Release);
        Ok(())
    }

    /// Takes the advancements of a reload. The ones that plugins added stay on top, and
    /// each player loads the new catalogue on their next tick.
    pub(super) fn replace(&self, source: Source) {
        self.state().source = source;
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Every advancement of the catalogue as it is now.
    pub(super) fn all(&self) -> Vec<ListedAdvancement> {
        let (_, catalogue) = self.current();
        let at = |i| catalogue.advancement(i);
        let nodes = catalogue.indices().filter_map(at).map(|a| {
            let criteria = a.criteria().filter_map(|c| catalogue.criterion(c));
            ListedAdvancement {
                id: a.id.to_string(),
                parent: a.parent.and_then(at).map(|p| p.id.to_string()),
                criteria: criteria.map(|c| c.name.to_string()).collect(),
            }
        });
        nodes.collect()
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
