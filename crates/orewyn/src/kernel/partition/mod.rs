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

/// The region map of each world, the positions and circuits that feed it, and the
/// partition that follows from them.
#[derive(Debug, Default)]
pub(crate) struct Partitions {
    maps: BTreeMap<String, WorldMap>,
    /// Where each player is, as the client last said.
    pub(crate) positions: BTreeMap<EntityId, Position>,
    region: BTreeMap<EntityId, (String, RegionKey)>,
    /// The sections that hold a loaded circuit block, by world.
    circuits: BTreeMap<String, BTreeSet<Section>>,
    /// The sections in the footprint of a player or a ticket, by world, as of the last update.
    footprints: BTreeMap<String, BTreeSet<Section>>,
    /// Whether the map must be brought up to date this tick.
    dirty: bool,
    /// Set when the partition changed and the directory has not heard of it.
    published_stale: bool,
    settings: Option<Settings>,
    simulation_distance: u32,
    /// The sections that chunk tickets keep active with no player, by world.
    kept: BTreeMap<String, BTreeSet<Section>>,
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

    /// Sets the sections that the tickets of a world keep active.
    pub(crate) fn keep(&mut self, world: &str, sections: impl Iterator<Item = Section>) {
        self.kept.insert(world.to_owned(), sections.collect());
        self.dirty = true;
    }

    /// Forgets the tickets of the worlds that are gone.
    pub(crate) fn retain_kept(&mut self, there: impl Fn(&str) -> bool) {
        let before = self.kept.len();
        self.kept
            .retain(|w, sections| there(w) && !sections.is_empty());
        self.dirty |= self.kept.len() != before;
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

    /// Changes how far around a player sections are active.
    pub(crate) fn set_simulation_distance(&mut self, chunks: u32) {
        self.simulation_distance = chunks;
        self.dirty = true;
    }

    /// Sets the sections that hold a loaded circuit block in a world.
    pub(crate) fn set_circuits(&mut self, world: &str, sections: BTreeSet<Section>) {
        let before = self.circuits.get(world);
        if before.map_or(sections.is_empty(), |b| *b == sections) {
            return;
        }
        self.dirty = true;
        if sections.is_empty() {
            self.circuits.remove(world);
        } else {
            self.circuits.insert(world.to_owned(), sections);
        }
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

    /// Whether a player or a ticket keeps the section of a column of blocks active. A region also holds the
    /// sections of the circuits that reach out of the footprints, where no entity runs.
    pub(crate) fn in_footprint(&self, world: &str, x: i32, z: i32) -> bool {
        let section = Section::of_block(f64::from(x), f64::from(z));
        self.footprints
            .get(world)
            .is_some_and(|s| s.contains(&section))
    }

    /// The sections that the players of `members` and the tickets keep active, by world.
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
        for (world, sections) in &self.kept {
            active.entry(world.clone()).or_default().extend(sections);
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
        self.footprints = self.active(members);
        let mut active = self.footprints.clone();
        for (world, sections) in &mut active {
            if let Some(circuits) = self.circuits.get(world) {
                follow(sections, circuits, settings.buffer);
            }
        }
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

/// Adds the circuit sections that chain to `active`, each within `buffer` of the one before, so
/// that a circuit that a player's footprint touches is in that player's region. A circuit that
/// no footprint reaches opens no region: none of its blocks ticks.
fn follow(active: &mut BTreeSet<Section>, circuits: &BTreeSet<Section>, buffer: u32) {
    let mut rest = circuits.clone();
    let mut front: Vec<Section> = active.iter().copied().collect();
    while let Some(at) = front.pop() {
        rest.retain(|s| {
            let near = s.distance(at) <= buffer;
            if near {
                active.insert(*s);
                front.push(*s);
            }
            !near
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_circuits_that_chain_to_a_footprint_are_followed() {
        let at = |x| Section { x, z: 0 };
        let mut active = BTreeSet::from([at(0)]);
        follow(&mut active, &BTreeSet::from([at(1), at(2), at(5)]), 1);
        assert_eq!(active, BTreeSet::from([at(0), at(1), at(2)]));
    }
}
