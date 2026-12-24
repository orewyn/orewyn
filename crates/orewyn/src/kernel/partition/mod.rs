//! Region partitions of the store: which region of its world holds each
//! entity ([ADR 0072](../../../docs/adr/0072-regions-are-partitions-by-membership.md)).
//!
//! Like a world ([ADR 0034](../../../docs/adr/0034-worlds-as-store-partitions.md)),
//! a region is a membership list over one set of component arrays. An entity
//! changes region when the map changes, at the start of a tick, and its ID
//! and components stay as they are.

mod position;

use std::collections::{BTreeMap, BTreeSet};

use crate::model::{RegionKey, Section};

pub(crate) use position::Position;

use crate::kernel::region::{Change, Settings, WorldMap, corners, footprint};
use crate::kernel::store::EntityId;

/// The region map of each world, the positions that feed it, and the
/// partition that follows from both.
#[derive(Debug, Default)]
pub(crate) struct Partitions {
    maps: BTreeMap<String, WorldMap>,
    /// Where each player is, as the client last said.
    pub(crate) positions: BTreeMap<EntityId, Position>,
    region: BTreeMap<EntityId, (String, RegionKey)>,
    /// Whether the map must be brought up to date this tick.
    dirty: bool,
    /// Set when the partition changed and the directory has not heard of it.
    published_stale: bool,
    settings: Option<Settings>,
    simulation_distance: u32,
}

impl Partitions {
    pub(crate) fn new(settings: Settings, simulation_distance: u32) -> Self {
        Self {
            settings: Some(settings),
            simulation_distance,
            dirty: true,
            ..Self::default()
        }
    }

    /// Marks that a position, a presence or a world changed.
    pub(crate) fn touch(&mut self) {
        self.dirty = true;
    }

    /// Sets where an entity is. The region map only depends on the sections around a player, so
    /// a step inside them leaves it as it is.
    pub(crate) fn place(&mut self, entity: EntityId, position: Position) {
        let before = self.positions.insert(entity, position);
        let distance = self.simulation_distance;
        let around = |p: Position| {
            let [x, _, z] = p.block();
            (Section::of_block(x, z), corners(p.block(), distance))
        };
        self.dirty |= before.map(around) != Some(around(position));
    }

    /// The region of an entity, when it has a position.
    pub(crate) fn region_of(&self, entity: EntityId) -> Option<&(String, RegionKey)> {
        self.region.get(&entity)
    }

    /// The region that holds a column of blocks of a world.
    pub(crate) fn region_at(&self, world: &str, x: i32, z: i32) -> Option<RegionKey> {
        self.maps
            .get(world)?
            .region_of(Section::of_block(f64::from(x), f64::from(z)))
    }

    /// The sections that the players of `members` keep active, by world.
    fn active(&self, members: &BTreeMap<EntityId, String>) -> BTreeMap<String, BTreeSet<Section>> {
        let mut active: BTreeMap<String, BTreeSet<Section>> = BTreeMap::new();
        for (entity, world) in members {
            if let Some(p) = self.positions.get(entity) {
                active
                    .entry(world.clone())
                    .or_default()
                    .extend(footprint(p.block(), self.simulation_distance));
            }
        }
        active
    }

    /// Brings the maps up to date for this tick and moves the entities:
    /// merges, splits and closes first, then the partition. Returns what
    /// changed, by world. A tick where nothing moved and no gap waits costs
    /// nothing.
    pub(crate) fn update(
        &mut self,
        tick: u64,
        members: &BTreeMap<EntityId, String>,
    ) -> Vec<(String, Change)> {
        let waiting = self
            .maps
            .values()
            .any(|m| m.regions().values().any(|r| r.gap_since.is_some()));
        if !self.dirty && !waiting {
            return Vec::new();
        }
        self.dirty = false;
        let Some(settings) = self.settings else {
            return Vec::new();
        };
        let mut active = self.active(members);
        for world in self.maps.keys() {
            active.entry(world.clone()).or_default();
        }
        let mut out = Vec::new();
        for (world, sections) in &active {
            let map = self.maps.entry(world.clone()).or_default();
            for c in map.update(tick, sections, &settings) {
                out.push((world.clone(), c));
            }
        }
        self.maps.retain(|_, m| !m.is_empty());
        let region: BTreeMap<EntityId, (String, RegionKey)> = members
            .iter()
            .filter_map(|(e, w)| {
                let p = self.positions.get(e)?;
                let [x, _, z] = p.block();
                let key = self.maps.get(w)?.region_of(Section::of_block(x, z))?;
                Some((*e, (w.clone(), key)))
            })
            .collect();
        if region != self.region {
            self.published_stale = true;
            self.region = region;
        }
        out
    }

    /// Whether the partition differs from the last time it was published.
    pub(crate) fn changed(&mut self) -> bool {
        std::mem::take(&mut self.published_stale)
    }

    /// The region of each entity, for the directory that plugins reach.
    pub(crate) fn snapshot(&self) -> BTreeMap<EntityId, (String, u64)> {
        self.region
            .iter()
            .map(|(e, (w, k))| (*e, (w.clone(), k.0)))
            .collect()
    }

    /// Forgets an entity.
    pub(crate) fn forget(&mut self, entity: EntityId) {
        self.positions.remove(&entity);
        if self.region.remove(&entity).is_some() {
            self.published_stale = true;
        }
        self.dirty = true;
    }
}
