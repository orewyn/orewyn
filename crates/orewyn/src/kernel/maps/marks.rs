//! Which markers each map has in this tick.

use std::collections::BTreeSet;

use super::{MapShelf, markers, on_map};
use crate::kernel::tick::State;
use crate::model::map::{MapData, Marker};

impl State {
    /// The markers of each map that someone has, and who has to hear of a change.
    pub(super) fn mark_maps(&mut self, atlas: &MapShelf) {
        let ids: BTreeSet<i32> = self.charts.holders.keys().map(|k| k.0).collect();
        self.charts.markers.retain(|id, _| ids.contains(id));
        for id in ids {
            let Some(map) = atlas.get(id) else { continue };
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
            let off = [markers::OFF, markers::LIMITS].contains(&kind);
            if let Some(&kind) = types.get(kind) {
                let mut marker = markers::marker(map, kind, spot, time);
                // As in vanilla, a player off the map is not turned.
                if off {
                    marker.rotation = 0;
                }
                found.push(marker);
            }
        };
        let carriers = self
            .charts
            .holders
            .range(on_map(id))
            .filter(|h| h.1.carries);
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
        for target in self
            .charts
            .targets
            .get(&id)
            .into_iter()
            .flat_map(|t| t.values())
        {
            let spot = markers::Spot {
                x: target.x,
                z: target.z,
                yaw: target.rotation.into(),
            };
            if markers::shown(map, spot) {
                add(&target.kind, spot);
            }
        }
        for banner in &map.banners {
            let (kind, spot) = markers::of_banner(banner);
            if let Some(&kind) = types.get(&kind).filter(|_| markers::shown(map, spot)) {
                found.push(Marker {
                    name: banner.name.clone(),
                    ..markers::marker(map, kind, spot, time)
                });
            }
        }
        found
    }
}
