//! Filled maps: the drawing of the land that players walk over, the markers, and what each
//! client is sent of them.

mod draw;
mod frames;
mod markers;
mod new;
mod shelf;
mod surface;

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::inventory::OFF_HAND;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;
use crate::model::item::MapTarget;
use crate::model::map::{MapData, MapPatch, MapUpdate, Marker, SIDE};

pub(crate) use shelf::MapShelf;

/// Markers are sent every fifth time that there is something new to send, as in vanilla.
const MARKER_PACE: u32 = 5;

/// What one player's client has of one map.
#[derive(Debug)]
struct Holder {
    /// The pixels that the client does not have yet.
    dirty: draw::Changed,
    markers_dirty: bool,
    /// How often new markers were due.
    paced: u32,
    /// The passes of drawing so far.
    step: u32,
    carries: bool,
}

impl Default for Holder {
    fn default() -> Self {
        let all = u8::try_from(SIDE - 1).unwrap_or(u8::MAX);
        Self {
            dirty: Some([0, 0, all, all]),
            markers_dirty: true,
            paced: 0,
            step: 0,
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
}

/// A map in a player's inventory.
struct Carried {
    id: i32,
    held: bool,
    targets: Vec<MapTarget>,
}

impl State {
    /// Draws the held maps and sends each client what is new of the maps that it has.
    pub(crate) fn tick_maps(&mut self) {
        let Some(shelf) = self.inventories.maps.clone() else {
            return;
        };
        let players = self.everyone();
        let present: BTreeSet<EntityId> = players.iter().copied().collect();
        self.charts.holders.retain(|(_, p), _| present.contains(p));
        for holder in self.charts.holders.values_mut() {
            holder.carries = false;
        }
        for &player in &players {
            for carried in self.carried_maps(player, &shelf) {
                self.carry_map(player, &shelf, carried);
            }
        }
        let framed = self.tick_framed_maps(&shelf);
        self.charts
            .holders
            .retain(|key, holder| holder.carries || framed.contains(key));
        self.mark_maps(&shelf);
        self.send_maps(&shelf);
    }

    /// Writes the maps that changed, and returns those that were not written, which are
    /// tried again.
    pub(crate) fn save_maps(&mut self) -> Vec<String> {
        let shelf = self.inventories.maps.as_ref();
        let failed = shelf.map_or_else(Vec::new, |s| s.save_changed());
        self.save_failed(failed.len() as u64);
        failed.into_iter().map(|id| format!("map {id}")).collect()
    }

    /// The maps that a player carries, each once.
    fn carried_maps(&mut self, player: EntityId, shelf: &MapShelf) -> Vec<Carried> {
        let inventory = self.inventory(player);
        let off_hand = inventory.own.get(OFF_HAND).and_then(Option::as_ref);
        let hands = [inventory.held(), off_hand];
        let mut maps: BTreeMap<i32, Carried> = BTreeMap::new();
        for (in_hand, stack) in hands.into_iter().flatten().map(|s| (true, s)).chain(
            inventory.own.iter().flatten().map(|s| (false, s)),
        ) {
            let Some(id) = shelf.store.map_id(stack) else {
                continue;
            };
            let map = maps.entry(id).or_insert_with(|| Carried {
                id,
                held: false,
                targets: shelf.store.targets(stack),
            });
            map.held |= in_hand;
        }
        maps.into_values().collect()
    }

    fn carry_map(&mut self, player: EntityId, shelf: &MapShelf, carried: Carried) {
        let Carried { id, held, targets } = carried;
        let Some(map) = shelf.get(id) else { return };
        if !targets.is_empty() {
            let known = self.charts.targets.entry(id).or_default();
            for target in targets {
                known.entry(target.key.clone()).or_insert(target);
            }
        }
        let holder = self.charts.holders.entry((id, player)).or_default();
        holder.carries = true;
        if !held || map.locked || self.members.get(&player) != Some(&map.dimension) {
            return;
        }
        holder.step = holder.step.wrapping_add(1);
        let step = holder.step;
        let Some(changed) = self.draw_map(player, map, id, step, shelf) else {
            return;
        };
        for (_, holder) in self.charts.holders.range_mut(on_map(id)) {
            holder.dirty = draw::join(holder.dirty, Some(changed));
        }
    }

    /// The markers of each map that someone has, and who has to hear of a change.
    fn mark_maps(&mut self, shelf: &MapShelf) {
        let ids: BTreeSet<i32> = self.charts.holders.keys().map(|k| k.0).collect();
        self.charts.markers.retain(|id, _| ids.contains(id));
        for id in ids {
            let Some(map) = shelf.get(id) else { continue };
            let markers = self.markers_of(id, &map);
            if self.charts.markers.get(&id) == Some(&markers) {
                continue;
            }
            self.charts.markers.insert(id, markers);
            for (_, holder) in self.charts.holders.range_mut(on_map(id)) {
                holder.markers_dirty = true;
            }
        }
    }

    fn markers_of(&self, id: i32, map: &MapData) -> Vec<Marker> {
        let types = &self.player_settings.map_rules.markers;
        let time = self.tick;
        let mut found = Vec::new();
        let mut add = |kind: &str, spot: markers::Spot| {
            if let Some(&kind) = types.get(kind) {
                found.push(markers::marker(map, kind, spot, time));
            }
        };
        let carriers = self.charts.holders.range(on_map(id)).filter(|h| h.1.carries);
        for (&(_, player), _) in carriers.filter(|_| map.tracking) {
            let here = self.members.get(&player) == Some(&map.dimension);
            let Some(at) = self.activity.positions.get(&player).filter(|_| here) else {
                continue;
            };
            let spot = markers::Spot {
                x: at.x,
                z: at.z,
                yaw: at.yaw.into(),
            };
            if let Some(kind) = markers::player_kind(map, spot) {
                add(kind, spot);
            }
        }
        for frame in map.frames.iter().filter(|_| map.tracking) {
            let spot = markers::Spot {
                x: frame.pos[0].into(),
                z: frame.pos[2].into(),
                yaw: frame.rotation.into(),
            };
            if markers::shown(map, spot) {
                add(markers::FRAME, spot);
            }
        }
        for target in self.charts.targets.get(&id).into_iter().flat_map(|t| t.values()) {
            let spot = markers::Spot {
                x: target.x,
                z: target.z,
                yaw: target.rotation.into(),
            };
            if markers::shown(map, spot) {
                add(&target.kind, spot);
            }
        }
        found
    }

    fn send_maps(&mut self, shelf: &MapShelf) {
        let mut updates = Vec::new();
        for (&(id, player), holder) in &mut self.charts.holders {
            let Some(map) = shelf.get(id) else { continue };
            let patch = holder.dirty.take().and_then(|area| patch(&map, area));
            let mut markers = None;
            if holder.markers_dirty {
                if holder.paced.is_multiple_of(MARKER_PACE) {
                    holder.markers_dirty = false;
                    markers = self.charts.markers.get(&id).cloned();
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
fn patch(map: &MapData, [x, z, east, south]: [u8; 4]) -> Option<MapPatch> {
    let (width, height) = (east - x + 1, south - z + 1);
    let rows = map.colors.chunks(SIDE).skip(z.into()).take(height.into());
    let colors = rows.flat_map(|row| row.iter().skip(x.into()).take(width.into()));
    Some(MapPatch {
        x,
        z,
        width,
        height,
        colors: colors.copied().collect(),
    })
}

