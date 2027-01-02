//! Splits what the kernel keeps by world, so that each world can run on its own
//! ([ADR-0588](../../../../docs/adr/ADR-0588-split-the-state-by-world.md)).
//!
//! A part holds the rows of some worlds, their players and their entities. A row of a player
//! who is in no world, or of an entity that is gone, stays. Every implementation takes its struct apart with a pattern that names every
//! field and has no `..`, so that a new field does not compile until its owner says how it
//! splits.

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::entities::table::Tables;
use crate::kernel::store::EntityId;
#[cfg(test)]
pub(crate) use entities::EntityTables;
#[cfg(test)]
pub(crate) use players::PlayerTables;
pub(crate) use saves::{Saves, give_back, lend};
#[cfg(test)]
pub(crate) use worlds::WorldTables;

pub(crate) mod bench;
mod entities;
mod players;
mod saves;
mod state;
#[cfg(test)]
mod tests;
mod worlds;

/// The worlds that leave, and the players and entities in them.
#[derive(Debug)]
pub(crate) struct Part {
    worlds: BTreeSet<String>,
    players: BTreeSet<EntityId>,
    /// What clients know by an ID that no table of entities has: NPCs, boats, minecarts,
    /// blocks in the air and placed entities of the worlds.
    pub(crate) shown: BTreeSet<EntityId>,
    /// The entities of the worlds, while what is kept by entity is split off.
    pub(crate) entities: Tables,
    /// Which of the parts of this split it is, from 0.
    index: u64,
    /// How many parts the split makes.
    of: u64,
    /// The saves of the worlds, which keep what several worlds can share.
    pub(crate) saves: Saves,
}

impl Part {
    /// Part `index` of `of`, which holds `worlds` and the players that `members` has in them.
    pub(crate) fn new(
        worlds: BTreeSet<String>,
        members: &BTreeMap<EntityId, String>,
        index: u64,
        of: u64,
    ) -> Self {
        let players = members
            .iter()
            .filter(|(_, world)| worlds.contains(*world))
            .map(|(&player, _)| player)
            .collect();
        Self {
            worlds,
            players,
            shown: BTreeSet::new(),
            entities: Tables::default(),
            index,
            of,
            saves: Saves::default(),
        }
    }

    /// Whether the rows of `id`, a player or an entity, leave with this part.
    pub(crate) fn has(&self, id: EntityId) -> bool {
        self.players.contains(&id) || self.shown.contains(&id) || self.entities.contains_key(&id)
    }

    pub(crate) fn has_world(&self, world: &str) -> bool {
        self.worlds.contains(world)
    }
}

/// A part of the state that splits by world.
///
/// Lists are put together in the order of the joins, which is the order of the worlds.
pub(crate) trait Split {
    /// Takes out the rows of the worlds of `part` and of their players.
    #[must_use]
    fn split(&mut self, part: &Part) -> Self;

    /// Takes them back.
    fn join(&mut self, other: Self);
}

/// A map keyed by player or entity.
impl<V> Split for BTreeMap<EntityId, V> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |&player, _| part.has(player)).collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A map keyed by world.
impl<V> Split for BTreeMap<String, V> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |world, _| part.has_world(world))
            .collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A map keyed by player or entity and something else.
impl<K: Ord, V> Split for BTreeMap<(EntityId, K), V> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |key, _| part.has(key.0)).collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A map keyed by world and something else.
impl<K: Ord, V> Split for BTreeMap<(String, K), V> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |key, _| part.has_world(&key.0))
            .collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A set keyed by world and something else.
impl<K: Ord> Split for BTreeSet<(String, K)> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |key| part.has_world(&key.0)).collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A set of players or entities.
impl Split for BTreeSet<EntityId> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |&player| part.has(player)).collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A set keyed by player or entity and something else.
impl<K: Ord> Split for BTreeSet<(EntityId, K)> {
    fn split(&mut self, part: &Part) -> Self {
        self.extract_if(.., |key| part.has(key.0)).collect()
    }

    fn join(&mut self, mut other: Self) {
        self.append(&mut other);
    }
}

/// A list whose rows start with their player.
impl<V> Split for Vec<(EntityId, V)> {
    fn split(&mut self, part: &Part) -> Self {
        rows(self, |row| part.has(row.0))
    }

    fn join(&mut self, other: Self) {
        self.extend(other);
    }
}

/// Takes the rows that `leaves` names out of a list, and keeps the order of both halves.
pub(crate) fn rows<T>(list: &mut Vec<T>, mut leaves: impl FnMut(&T) -> bool) -> Vec<T> {
    list.extract_if(.., |row| leaves(row)).collect()
}

/// Numbers for asks, which stay unique over all parts: part `i` of `n` takes every `n`th.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Numbers {
    last: u64,
    step: u64,
    /// `last` as the split set it, so that a part that took none changes nothing.
    start: u64,
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            last: 0,
            step: 1,
            start: 0,
        }
    }
}

impl Numbers {
    /// The next number. The first is 1.
    pub(crate) fn take(&mut self) -> u64 {
        self.last = self.last.wrapping_add(self.step);
        self.last
    }
}

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for Numbers {
    fn split(&mut self, part: &Part) -> Self {
        let step = self.step * part.of;
        // One step before the first number of this part, which may be before zero.
        let last = self
            .last
            .wrapping_add(self.step * (part.index + 1))
            .wrapping_sub(step);
        Self {
            last,
            step,
            start: last,
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            last,
            step: _,
            start,
        } = other;
        if last != start {
            self.last = self.last.max(last);
        }
    }
}
