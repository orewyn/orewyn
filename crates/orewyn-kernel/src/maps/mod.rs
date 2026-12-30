//! Filled maps: who has which, their markers, and what each client is sent of them. Who
//! draws them is not decided here.

mod frames;
mod made;
mod markers;
mod marks;
mod plugins;
mod shelf;

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;
use crate::model::item::MapTarget;
use crate::model::map::{MapData, MapPatch, MapUpdate, Marker, SIDE};

pub(crate) use made::LootMade;
pub(crate) use plugins::{MapAsk, MapEdit, Overlays};
use shelf::Area;
pub(crate) use shelf::{MapShelf, fits};

/// Markers are sent every fifth time that there is something new to send, as in vanilla.
const MARKER_PACE: u32 = 5;
/// How many maps a client is sent pixels of in one tick. The rest follow in the next
/// ticks, so that a wall of maps does not fill the queue of a client.
const PATCHES: usize = 16;

/// What one player's client has of one map.
#[derive(Debug)]
struct Holder {
    /// The pixels that the client does not have yet.
    dirty: Option<Area>,
    markers_dirty: bool,
    /// How often new markers were due.
    paced: u32,
    carries: bool,
}

impl Default for Holder {
    fn default() -> Self {
        let all = u8::try_from(SIDE - 1).unwrap_or(u8::MAX);
        Self {
            dirty: Some([0, 0, all, all]),
            markers_dirty: true,
            paced: 0,
            carries: false,
        }
    }
}

/// Who has which map, and the markers on each.
#[derive(Debug, Default)]
pub(crate) struct Charts {
    holders: BTreeMap<(i32, EntityId), Holder>,
    /// The markers that items brought, by map and key.
    targets: BTreeMap<i32, BTreeMap<String, MapTarget>>,
    /// The markers of each map as the last tick left them.
    markers: BTreeMap<i32, Vec<Marker>>,
    /// Who saw which map in a frame at the last look at the frames.
    framed: BTreeSet<(i32, EntityId)>,
    overlays: Overlays,
}

/// A map in a player's inventory.
struct Carried {
    id: i32,
    targets: Vec<MapTarget>,
}

impl State {
    /// Sends each client what is new of the maps that it has.
    pub(crate) fn tick_maps(&mut self) {
        let Some(atlas) = self.inventories.maps.clone() else {
            return;
        };
        let players = self.everyone();
        let present: BTreeSet<EntityId> = players.iter().copied().collect();
        self.charts.holders.retain(|(_, p), _| present.contains(p));
        self.charts.overlays.keep_players(|p| present.contains(&p));
        for holder in self.charts.holders.values_mut() {
            holder.carries = false;
        }
        for &player in &players {
            for carried in self.carried_maps(player, &atlas) {
                self.carry_map(player, &atlas, carried);
            }
        }
        self.tick_framed_maps(&atlas);
        let framed = &self.charts.framed;
        self.charts
            .holders
            .retain(|key, holder| holder.carries || framed.contains(key));
        for (id, area) in atlas.take_painted() {
            for (_, holder) in self.charts.holders.range_mut(on_map(id)) {
                holder.dirty = Some(shelf::join(holder.dirty, area));
            }
        }
        self.mark_maps(&atlas);
        self.send_maps(&atlas);
    }

    /// Writes the maps that changed, and returns those that were not written, which are
    /// tried again.
    pub(crate) fn save_maps(&mut self) -> Vec<String> {
        let atlas = self.inventories.maps.as_ref();
        let failed = atlas.map_or_else(Vec::new, |s| s.save_changed());
        self.save_failed(failed.len() as u64);
        failed.into_iter().map(|id| format!("map {id}")).collect()
    }

    /// The maps that a player carries, each once.
    fn carried_maps(&mut self, player: EntityId, atlas: &MapShelf) -> Vec<Carried> {
        let inventory = self.inventory(player);
        let mut maps: BTreeMap<i32, Carried> = BTreeMap::new();
        for stack in inventory.own.iter().flatten() {
            let Some(id) = atlas.store.map_id(stack) else {
                continue;
            };
            maps.entry(id).or_insert_with(|| Carried {
                id,
                targets: atlas.store.targets(stack),
            });
        }
        maps.into_values().collect()
    }

    fn carry_map(&mut self, player: EntityId, atlas: &MapShelf, carried: Carried) {
        let Carried { id, targets } = carried;
        if atlas.get(id).is_none() {
            return;
        }
        if !targets.is_empty() {
            let known = self.charts.targets.entry(id).or_default();
            for target in targets {
                known.entry(target.key.clone()).or_insert(target);
            }
        }
        self.charts.holders.entry((id, player)).or_default().carries = true;
    }

    fn send_maps(&mut self, atlas: &MapShelf) {
        let mut updates = Vec::new();
        let mut patched: BTreeMap<EntityId, usize> = BTreeMap::new();
        for (&(id, player), holder) in &mut self.charts.holders {
            if holder.dirty.is_none() && !holder.markers_dirty {
                continue;
            }
            let Some(map) = atlas.get(id) else { continue };
            let sent = patched.entry(player).or_default();
            let due = holder.dirty.take_if(|_| *sent < PATCHES);
            *sent += usize::from(due.is_some());
            let patch = due.map(|area| {
                let mut patch = patch(&map, area);
                let overlays = &self.charts.overlays;
                overlays.cover((id, player), area, &mut patch.colors);
                patch
            });
            let mut markers = None;
            if holder.markers_dirty {
                if holder.paced.is_multiple_of(MARKER_PACE) {
                    holder.markers_dirty = false;
                    let mut all = self.charts.markers.get(&id).cloned().unwrap_or_default();
                    all.extend(self.charts.overlays.cursors(id, player));
                    markers = Some(all);
                }
                holder.paced = holder.paced.wrapping_add(1);
            }
            if patch.is_some() || markers.is_some() {
                let update = MapUpdate {
                    id,
                    scale: map.scale,
                    locked: map.locked,
                    markers,
                    patch,
                };
                updates.push((player, update));
            }
        }
        for (player, update) in updates {
            self.send_command(player, PlayerCommand::Map(Box::new(update)));
        }
    }
}

/// The holders of the map `id`.
fn on_map(id: i32) -> std::ops::RangeInclusive<(i32, EntityId)> {
    (id, EntityId(u64::MIN))..=(id, EntityId(u64::MAX))
}

/// The pixels of `area` as a client takes them.
fn patch(map: &MapData, [x, z, east, south]: [u8; 4]) -> MapPatch {
    let (width, height) = (east - x + 1, south - z + 1);
    let rows = map.colors.chunks(SIDE).skip(z.into()).take(height.into());
    let colors = rows.flat_map(|row| row.iter().skip(x.into()).take(width.into()));
    MapPatch {
        x,
        z,
        width,
        height,
        colors: colors.copied().collect(),
    }
}
