//! The maps in memory: what was read, drawn or made and not yet written.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::model::item::{ItemStack, MapChange, MapStore, Maps, NewMap};
use crate::model::map::{MAX_SCALE, MapData, MapPatch, MapRules, SIDE};

#[derive(Debug, Default)]
struct Shelved {
    /// The maps read so far. `ponytail:` a map stays in memory until the instance stops.
    /// Upgrade path: drop those that no player carries and no loaded frame holds.
    maps: BTreeMap<i32, Arc<MapData>>,
    /// Those that the save does not have or cannot read, which are not looked for again.
    missing: BTreeSet<i32>,
    /// Those that the save does not have as they are.
    changed: BTreeSet<i32>,
    /// The pixels painted since the tick last told the holders.
    painted: BTreeMap<i32, Area>,
}

/// A rectangle of pixels: `[west, north, east, south]`, all inclusive.
pub(super) type Area = [u8; 4];

/// The smallest rectangle that holds both.
pub(super) fn join(a: Option<Area>, b: Area) -> Area {
    let [x0, z0, x1, z1] = a.unwrap_or(b);
    let [a0, b0, a1, b1] = b;
    [x0.min(a0), z0.min(b0), x1.max(a1), z1.max(b1)]
}

/// Whether `patch` is a rectangle of the map with a colour for each pixel.
pub(crate) fn fits(patch: &MapPatch) -> bool {
    let [x, z, width, height] = [patch.x, patch.z, patch.width, patch.height].map(usize::from);
    width > 0
        && height > 0
        && x + width <= SIDE
        && z + height <= SIDE
        && patch.colors.len() == width * height
}

/// Writes `patch` into the drawing. Returns what changed, `None` if nothing did or the
/// patch does not fit the map.
pub(super) fn apply(colors: &mut [u8], patch: &MapPatch) -> Option<Area> {
    let [x, z, width, height] = [patch.x, patch.z, patch.width, patch.height].map(usize::from);
    if !fits(patch) || z + height > SIDE {
        return None;
    }
    let mut changed = None;
    for (dz, row) in patch.colors.chunks(width).enumerate() {
        for (dx, &color) in row.iter().enumerate() {
            let pixel = colors.get_mut((z + dz) * SIDE + x + dx)?;
            if *pixel != color {
                *pixel = color;
                let at = [u8::try_from(x + dx).ok()?, u8::try_from(z + dz).ok()?];
                changed = Some(join(changed, [at[0], at[1], at[0], at[1]]));
            }
        }
    }
    changed
}

/// The maps of the save, shared by the tick and the screens of the cartography tables.
#[derive(Debug)]
pub(crate) struct MapShelf {
    pub(super) store: Arc<dyn MapStore>,
    shelved: Mutex<Shelved>,
    /// Held while a new map takes its ID.
    making: Mutex<()>,
    pub(crate) of_loot: super::made::OfLoot,
    /// The vanilla data that plugins name cursors with.
    pub(crate) rules: Arc<MapRules>,
}

impl MapShelf {
    pub(crate) fn new(store: Arc<dyn MapStore>) -> Self {
        Self {
            store,
            shelved: Mutex::default(),
            making: Mutex::default(),
            of_loot: super::made::OfLoot::default(),
            rules: Arc::default(),
        }
    }

    /// The same, with the cursor types that plugins may name.
    pub(crate) fn with_rules(mut self, rules: Arc<MapRules>) -> Self {
        self.rules = rules;
        self
    }

    fn shelved(&self) -> MutexGuard<'_, Shelved> {
        self.shelved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The map `id`, from memory or the save.
    ///
    /// `ponytail:` the first look at a map reads its file on the tick thread. Upgrade path:
    /// read it beside the chunks.
    pub(crate) fn get(&self, id: i32) -> Option<Arc<MapData>> {
        let mut shelved = self.shelved();
        if let Some(map) = shelved.maps.get(&id) {
            return Some(Arc::clone(map));
        }
        if shelved.missing.contains(&id) {
            return None;
        }
        let read = self.store.read(id);
        let read = read.map_err(|e| tracing::error!(exception.message = %e, "a map was not read"));
        let Some(map) = read.ok().flatten().map(Arc::new) else {
            shelved.missing.insert(id);
            return None;
        };
        shelved.maps.insert(id, Arc::clone(&map));
        Some(map)
    }

    /// Puts the changed data of a map back, to be written at the next save.
    pub(super) fn put(&self, id: i32, map: Arc<MapData>) {
        let mut shelved = self.shelved();
        shelved.maps.insert(id, map);
        shelved.changed.insert(id);
    }

    /// Paints a rectangle of an unlocked map, which its holders are sent at the next tick.
    pub(super) fn paint(&self, id: i32, patch: &MapPatch) {
        let Some(mut map) = self.get(id).filter(|m| !m.locked) else {
            return;
        };
        let Some(area) = apply(&mut Arc::make_mut(&mut map).colors, patch) else {
            return;
        };
        self.put(id, map);
        let mut shelved = self.shelved();
        let before = shelved.painted.get(&id).copied();
        shelved.painted.insert(id, join(before, area));
    }

    /// Sets whether a map marks players and frames.
    pub(super) fn set_tracking(&self, id: i32, tracking: bool) {
        let Some(mut map) = self.get(id).filter(|m| m.tracking != tracking) else {
            return;
        };
        Arc::make_mut(&mut map).tracking = tracking;
        self.put(id, map);
    }

    /// What was painted since the last call, by map.
    pub(super) fn take_painted(&self) -> BTreeMap<i32, Area> {
        std::mem::take(&mut self.shelved().painted)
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
        let mut shelved = self.shelved();
        shelved.missing.remove(&id);
        shelved.maps.insert(id, Arc::new(map));
        Ok(())
    }

    /// Makes a new map of `data` and returns its ID. Plugins of several threads make
    /// maps, so no two of them may take the same ID.
    pub(crate) fn create(&self, data: MapData) -> Option<i32> {
        let _one = self.making.lock().unwrap_or_else(PoisonError::into_inner);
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
        self.store
            .map_id(map)
            .is_some_and(|id| self.get(id).is_some())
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
