//! The active sections of each world, a pure function of what players, tickets and circuits
//! hold: no clock, no thread and no order of arrival is read.

use std::collections::{BTreeMap, BTreeSet};

use crate::model::Section;

use crate::kernel::grid::Columns;
use crate::kernel::region::{Position, corners, footprint};
use crate::kernel::store::EntityId;

/// How many sections apart two circuit sections may be and still be one circuit.
pub(crate) const CIRCUIT_REACH: u32 = 1;

/// The positions and circuits that keep sections active, and the sections that follow.
mod split;

#[derive(Debug, Default)]
pub(crate) struct Activity {
    /// Where each player is, as the client last said.
    pub(crate) positions: crate::kernel::tracked::Tracked<Position>,
    /// The sections that hold a loaded circuit block, by world.
    circuits: BTreeMap<String, BTreeSet<Section>>,
    /// The sections that chunk tickets keep active with no player, by world.
    kept: BTreeMap<String, BTreeSet<Section>>,
    /// The sections in the footprint of a player or a ticket, by world, as of the last update.
    footprints: BTreeMap<String, BTreeSet<Section>>,
    /// Rises each time the footprints are made again.
    revision: u64,
    /// The footprints and the circuits that reach into them, as of the last update.
    active: BTreeMap<String, BTreeSet<Section>>,
    /// The footprints as columns of blocks, for the entities in them.
    columns: BTreeMap<String, Columns>,
    /// Whether the sections must be brought up to date this tick.
    dirty: bool,
    simulation_distance: u32,
}

impl Activity {
    pub(crate) fn new(simulation_distance: u32) -> Self {
        Self {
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

    /// Sets where an entity is. The active sections only depend on the sections around a
    /// player, so a step inside them leaves them as they are.
    pub(crate) fn place(&mut self, entity: EntityId, position: Position) {
        let before = self.positions.insert(entity, position);
        let distance = self.simulation_distance;
        let around = |p: Position| corners(p.block(), distance);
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

    /// Whether the section of a column of blocks is active: in a footprint, or part of a
    /// circuit that reaches into one.
    pub(crate) fn is_active(&self, world: &str, x: i32, z: i32) -> bool {
        holds(&self.active, world, x, z)
    }

    /// Whether a player or a ticket keeps the section of a column of blocks active. No entity
    /// runs in the sections of the circuits that reach out of the footprints.
    pub(crate) fn in_footprint(&self, world: &str, x: i32, z: i32) -> bool {
        holds(&self.footprints, world, x, z)
    }

    /// The columns of blocks of the footprints, by world.
    pub(crate) fn footprint_columns(&self) -> &BTreeMap<String, Columns> {
        &self.columns
    }

    /// The footprint of a world, as of the last update.
    pub(crate) fn footprint(&self, world: &str) -> Option<&BTreeSet<Section>> {
        self.footprints.get(world)
    }

    /// Which update the footprints are of.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The sections that the players of `members` and the tickets keep active, by world.
    fn footprints_of(
        &self,
        members: &BTreeMap<EntityId, String>,
    ) -> BTreeMap<String, BTreeSet<Section>> {
        let mut all: BTreeMap<String, BTreeSet<Section>> = BTreeMap::new();
        for (entity, world) in members {
            if let Some(p) = self.positions.get(entity) {
                all.entry(world.clone())
                    .or_default()
                    .extend(footprint(p.block(), self.simulation_distance));
            }
        }
        for (world, sections) in &self.kept {
            all.entry(world.clone()).or_default().extend(sections);
        }
        all
    }

    /// Brings the sections up to date for this tick. A tick where nothing moved costs nothing.
    pub(crate) fn update(&mut self, members: &BTreeMap<EntityId, String>) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        self.footprints = self.footprints_of(members);
        let of_worlds = self.footprints.iter();
        let columns = of_worlds.map(|(w, s)| (w.clone(), Columns::of_sections(s)));
        self.columns = columns.collect();
        self.revision += 1;
        self.active = self.footprints.clone();
        for (world, sections) in &mut self.active {
            if let Some(circuits) = self.circuits.get(world) {
                follow(sections, circuits);
            }
        }
    }

    /// Forgets an entity.
    pub(crate) fn forget(&mut self, entity: EntityId) {
        self.positions.remove(&entity);
        self.dirty = true;
    }
}

fn holds(sections: &BTreeMap<String, BTreeSet<Section>>, world: &str, x: i32, z: i32) -> bool {
    let section = Section::of_block(f64::from(x), f64::from(z));
    sections.get(world).is_some_and(|s| s.contains(&section))
}

/// Adds the circuit sections that chain to `active`, each within [`CIRCUIT_REACH`] of the one
/// before, so that a circuit that a player's footprint touches runs as a whole. A circuit that
/// no footprint reaches stays inactive: none of its blocks ticks.
fn follow(active: &mut BTreeSet<Section>, circuits: &BTreeSet<Section>) {
    let mut rest = circuits.clone();
    let mut front: Vec<Section> = active.iter().copied().collect();
    while let Some(at) = front.pop() {
        rest.retain(|s| {
            let near = s.distance(at) <= CIRCUIT_REACH;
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
        follow(&mut active, &BTreeSet::from([at(1), at(2), at(5)]));
        assert_eq!(active, BTreeSet::from([at(0), at(1), at(2)]));
    }
}
