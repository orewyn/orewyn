//! What plugins put on maps: drawings and cursors for everyone or for one player.

use std::collections::BTreeMap;

use super::shelf::{self, Area};
use super::{Charts, on_map};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::map::{MapPatch, Marker, SIDE};

/// How many maps one player has drawings of their own on. Each takes 16 KiB a plugin.
const LAYERED: usize = 64;
/// How many lists of cursors one plugin keeps, one for each map and viewer.
const LISTS: usize = 1024;

/// One change of a map that a plugin asked for. A `viewer` of `None` is everyone.
#[derive(Debug)]
pub(crate) enum MapEdit {
    /// Pixels, into the saved drawing or over it for one player.
    Draw {
        viewer: Option<EntityId>,
        patch: MapPatch,
    },
    /// This plugin's cursors, in place of those it put before.
    Cursors {
        viewer: Option<EntityId>,
        cursors: Vec<Marker>,
    },
    /// Whether the map marks players and frames.
    Tracking(bool),
}

/// A change and who asked for it.
#[derive(Debug)]
pub(crate) struct MapAsk {
    pub plugin: String,
    pub id: i32,
    pub edit: MapEdit,
}

/// What plugins keep over the maps until a player leaves or the plugin stops. None of it
/// is saved.
#[derive(Debug, Default)]
pub(crate) struct Overlays {
    /// Pixels by map, player and plugin; colour 0 shows what is below.
    layers: BTreeMap<(i32, EntityId), BTreeMap<String, Vec<u8>>>,
    /// Cursors by map, viewer and plugin.
    cursors: BTreeMap<(i32, Option<EntityId>), BTreeMap<String, Vec<Marker>>>,
}

impl Overlays {
    /// Draws the layers of one player over the `area` of the saved drawing in `colors`,
    /// which holds that area row by row.
    pub(super) fn cover(&self, key: (i32, EntityId), [x, z, east, _]: Area, colors: &mut [u8]) {
        let width = usize::from(east - x) + 1;
        for layer in self.layers.get(&key).into_iter().flat_map(BTreeMap::values) {
            for (at, pixel) in colors.iter_mut().enumerate() {
                let under = (usize::from(z) + at / width) * SIDE + usize::from(x) + at % width;
                if let Some(&over) = layer.get(under).filter(|&&c| c != 0) {
                    *pixel = over;
                }
            }
        }
    }

    /// The cursors that `player` sees on the map `id`.
    pub(super) fn cursors(&self, id: i32, player: EntityId) -> Vec<Marker> {
        let seen = [None, Some(player)].map(|viewer| self.cursors.get(&(id, viewer)));
        let plugins = seen.into_iter().flatten().flat_map(BTreeMap::values);
        plugins.flatten().cloned().collect()
    }

    /// Writes a plugin's pixels for one player. Returns what changed.
    fn layer(&mut self, key: (i32, EntityId), plugin: &str, patch: &MapPatch) -> Option<Area> {
        if !self.layers.contains_key(&key) {
            if patch.colors.iter().all(|&c| c == 0) {
                return None;
            }
            let has = self.layers.keys().filter(|k| k.1 == key.1).count();
            if has >= LAYERED {
                tracing::warn!(
                    plugin.id = %plugin,
                    "a plugin's drawing for a player was dropped: too many maps"
                );
                return None;
            }
        }
        let plugins = self.layers.entry(key).or_default();
        let layer = plugins
            .entry(plugin.to_owned())
            .or_insert_with(|| vec![0; SIDE * SIDE]);
        let area = shelf::apply(layer, patch);
        // A drawing that is all clear again takes no room.
        if layer.iter().all(|&c| c == 0) {
            plugins.remove(plugin);
        }
        if plugins.is_empty() {
            self.layers.remove(&key);
        }
        area
    }

    fn set_cursors(&mut self, key: (i32, Option<EntityId>), plugin: String, cursors: Vec<Marker>) {
        if !cursors.is_empty() && !self.has_room(key, &plugin) {
            tracing::warn!(
                plugin.id = %plugin,
                "a plugin's cursors were dropped: too many lists"
            );
            return;
        }
        let plugins = self.cursors.entry(key).or_default();
        if cursors.is_empty() {
            plugins.remove(&plugin);
        } else {
            plugins.insert(plugin, cursors);
        }
        if plugins.is_empty() {
            self.cursors.remove(&key);
        }
    }

    /// Whether a plugin may keep a list of cursors under `key`.
    fn has_room(&self, key: (i32, Option<EntityId>), plugin: &str) -> bool {
        let kept = |p: &BTreeMap<String, Vec<Marker>>| p.contains_key(plugin);
        self.cursors.get(&key).is_some_and(kept)
            || self.cursors.values().filter(|p| kept(p)).count() < LISTS
    }

    /// Drops what was drawn for players who are gone.
    pub(super) fn keep_players(&mut self, present: impl Fn(EntityId) -> bool) {
        self.layers.retain(|(_, player), _| present(*player));
        self.cursors
            .retain(|(_, viewer), _| viewer.is_none_or(&present));
    }
}

impl Charts {
    /// Takes away what a plugin put over the maps, whose holders are sent them again.
    pub(crate) fn drop_plugin(&mut self, plugin: &str) {
        let mut drawn = Vec::new();
        for (&key, plugins) in &mut self.overlays.layers {
            if plugins.remove(plugin).is_some() {
                drawn.push(key);
            }
        }
        let mut marked = Vec::new();
        for (&(id, _), plugins) in &mut self.overlays.cursors {
            if plugins.remove(plugin).is_some() {
                marked.push(id);
            }
        }
        self.overlays.layers.retain(|_, p| !p.is_empty());
        self.overlays.cursors.retain(|_, p| !p.is_empty());
        let all = u8::try_from(SIDE - 1).unwrap_or(u8::MAX);
        for key in drawn {
            if let Some(holder) = self.holders.get_mut(&key) {
                holder.dirty = Some([0, 0, all, all]);
            }
        }
        for id in marked {
            for (_, holder) in self.holders.range_mut(on_map(id)) {
                holder.markers_dirty = true;
            }
        }
    }
}

impl State {
    /// Applies what a plugin asked for of the map `id`.
    pub(crate) fn apply_map(&mut self, ask: MapAsk) {
        let MapAsk { plugin, id, edit } = ask;
        let Some(atlas) = self.inventories.maps.clone() else {
            return;
        };
        match edit {
            MapEdit::Draw {
                viewer: None,
                patch,
            } => atlas.paint(id, &patch),
            MapEdit::Draw {
                viewer: Some(player),
                patch,
            } => {
                let Some(area) = self.charts.overlays.layer((id, player), &plugin, &patch) else {
                    return;
                };
                if let Some(holder) = self.charts.holders.get_mut(&(id, player)) {
                    holder.dirty = Some(shelf::join(holder.dirty, area));
                }
            }
            MapEdit::Cursors { viewer, cursors } => {
                self.charts
                    .overlays
                    .set_cursors((id, viewer), plugin, cursors);
                for (&(_, player), holder) in self.charts.holders.range_mut(on_map(id)) {
                    holder.markers_dirty |= viewer.is_none_or(|v| v == player);
                }
            }
            MapEdit::Tracking(tracking) => atlas.set_tracking(id, tracking),
        }
    }
}
