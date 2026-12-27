//! The maps in memory: what was read, drawn or made and not yet written.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::model::item::{ItemStack, MapChange, MapStore, Maps, NewMap};
use crate::model::map::{MAX_SCALE, MapData};

#[derive(Debug, Default)]
struct Shelved {
    /// The maps read so far. `ponytail:` a map stays in memory until the instance stops.
    /// Upgrade path: drop those that no player carries and no loaded frame holds.
    maps: BTreeMap<i32, Arc<MapData>>,
    /// Those that the save does not have as they are.
    changed: BTreeSet<i32>,
}

/// The maps of the save, shared by the tick and the screens of the cartography tables.
#[derive(Debug)]
pub(crate) struct MapShelf {
    pub(super) store: Arc<dyn MapStore>,
    shelved: Mutex<Shelved>,
}

impl MapShelf {
    pub(crate) fn new(store: Arc<dyn MapStore>) -> Self {
        Self {
            store,
            shelved: Mutex::default(),
        }
    }

    fn shelved(&self) -> MutexGuard<'_, Shelved> {
        self.shelved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The map `id`, from memory or the save.
    ///
    /// `ponytail:` the first look at a map reads its file on the tick thread. Upgrade path:
    /// read it beside the chunks.
    pub(super) fn get(&self, id: i32) -> Option<Arc<MapData>> {
        let mut shelved = self.shelved();
        if let Some(map) = shelved.maps.get(&id) {
            return Some(Arc::clone(map));
        }
        let read = self.store.read(id);
        let read = read.map_err(|e| tracing::error!(exception.message = %e, "a map was not read"));
        let map = Arc::new(read.ok()??);
        shelved.maps.insert(id, Arc::clone(&map));
        Some(map)
    }

    /// Puts the changed data of a map back, to be written at the next save.
    pub(super) fn put(&self, id: i32, map: Arc<MapData>) {
        let mut shelved = self.shelved();
        shelved.maps.insert(id, map);
        shelved.changed.insert(id);
    }

    /// The ID that the next new map takes, `ahead` maps after the next.
    fn next_id(&self, ahead: usize) -> Option<i32> {
        let last = self.store.last_id();
        let last = last
            .map_err(|e| tracing::error!(exception.message = %e, "the last map ID was not read"))
            .ok()?;
        // A save that keeps nothing still hands each ID out once.
        let held = self.shelved().maps.keys().next_back().copied();
        let last = last.max(held.unwrap_or(-1));
        last.checked_add(i32::try_from(ahead).ok()?)?.checked_add(1)
    }

    /// Writes a new map and keeps it.
    fn add(&self, id: i32, map: MapData) -> Result<(), String> {
        self.store.write(id, &map)?;
        self.shelved().maps.insert(id, Arc::new(map));
        Ok(())
    }

    /// Makes a new map of `data` and returns its ID.
    pub(super) fn create(&self, data: MapData) -> Option<i32> {
        let id = self.next_id(0)?;
        self.add(id, data)
            .map_err(|e| tracing::error!(exception.message = %e, "a map was not saved"))
            .ok()?;
        Some(id)
    }

    /// Writes the maps that changed and returns those that were not written, which are
    /// tried again.
    pub(crate) fn save_changed(&self) -> Vec<i32> {
        let changed: Vec<(i32, Arc<MapData>)> = {
            let mut shelved = self.shelved();
            let ids = std::mem::take(&mut shelved.changed);
            let map = |id| Some((id, Arc::clone(shelved.maps.get(&id)?)));
            ids.into_iter().filter_map(map).collect()
        };
        let mut failed = Vec::new();
        for (id, map) in changed {
            if let Err(e) = self.store.write(id, &map) {
                tracing::warn!(exception.message = %e, "a map was not saved");
                self.shelved().changed.insert(id);
                failed.push(id);
            }
        }
        failed
    }
}

impl Maps for MapShelf {
    fn saved(&self, map: &ItemStack) -> bool {
        self.store.map_id(map).is_some_and(|id| self.get(id).is_some())
    }

    fn offer(&self, map: &ItemStack, change: MapChange) -> Option<ItemStack> {
        if !self.store.writable() {
            return None;
        }
        let id = self.store.map_id(map)?;
        let data = self.get(id)?;
        // An explorer map locks and does not scale.
        let extendable = map.kind.name == "minecraft:filled_map" && data.scale < MAX_SCALE;
        if data.locked || (change == MapChange::Scale && !extendable) {
            return None;
        }
        self.store.stamped(&map.kind, 1, map, id, Some(change))
    }

    fn take(&self, offered: &ItemStack, ahead: usize) -> Option<(ItemStack, NewMap)> {
        let from = self.store.map_id(offered)?;
        let change = self.store.mark(offered)?;
        let id = self.next_id(ahead)?;
        let store = &self.store;
        let stack = store.stamped(&offered.kind, offered.count, offered, id, None)?;
        Some((stack, NewMap { id, from, change }))
    }

    fn save(&self, maps: &[NewMap]) -> Result<(), String> {
        for new in maps {
            let old = self.get(new.from).ok_or("the map is gone")?;
            let data = match new.change {
                MapChange::Lock => old.locked(),
                MapChange::Scale => old.scaled(),
            };
            self.add(new.id, data)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
