//! The entities of one world by ID ([`Tables`] holds one for each), and for each role that a step of the tick asks for, the IDs of those
//! that have it ([ADR-0551](../../../../docs/adr/ADR-0551-entities-indexed-by-role.md)).
//!
//! An entity that is handed out to be changed is looked at again before the next answer, so no
//! caller keeps the index.

use std::collections::{BTreeMap, BTreeSet, btree_map};

use orewyn_shared::world::mobs::Life;

use crate::kernel::crowding::crowds;
use crate::kernel::entities::saving::is_mob;
use crate::kernel::inventory::blocked::sitting_cat;
use crate::kernel::store::EntityId;

/// What a step of the tick asks entities for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    /// Moves by physics.
    Living,
    /// An item or orb that lies loose.
    Loose,
    /// Thrown, and flying.
    Shot,
    /// Spawned by the cycle.
    Natural,
    /// Has health.
    Wounded,
    /// Has a status effect.
    Affected,
    /// Has an age or love.
    Aging,
    /// Angry at someone.
    Angry,
    /// Picks up what lies loose.
    PicksUp,
    /// Hangs on a leash.
    Leashed,
    /// Carries riders.
    Ridden,
    /// Pushes others and is pushed.
    Crowding,
    /// A mob, which the gauges count.
    Mob,
    /// A sitting cat, which holds a chest shut.
    Seat,
}

const ROLES: [Role; 14] = [
    Role::Living,
    Role::Loose,
    Role::Shot,
    Role::Natural,
    Role::Wounded,
    Role::Affected,
    Role::Aging,
    Role::Angry,
    Role::PicksUp,
    Role::Leashed,
    Role::Ridden,
    Role::Crowding,
    Role::Mob,
    Role::Seat,
];

impl Role {
    fn holds(self, e: &Entity) -> bool {
        match self {
            Self::Living => e.living.is_some(),
            Self::Loose => e.loose.is_some(),
            Self::Shot => e.shot.is_some(),
            Self::Natural => e.natural.is_some(),
            Self::Wounded => e.wounds.health.is_some(),
            Self::Affected => !e.wounds.effects.is_empty(),
            Self::Aging => e.life != Life::default(),
            Self::Angry => e.anger.is_some(),
            Self::PicksUp => e.gear.as_ref().is_some_and(|g| g.picks_up),
            Self::Leashed => e.leash.is_some(),
            Self::Ridden => !e.riders.is_empty(),
            Self::Crowding => e.has_body() && e.kind.info().is_some_and(|k| crowds(k.name)),
            Self::Mob => e.kind.info().is_some_and(|k| is_mob(k.name)),
            Self::Seat => sitting_cat(e).is_some(),
        }
    }
}

/// The roles of an entity, a bit for each.
fn roles_of(e: &Entity) -> u16 {
    let held = ROLES.iter().filter(|r| r.holds(e));
    held.fold(0, |mask, &r| mask | 1 << r as u16)
}

/// The entities, in the order of their IDs.
#[derive(Debug, Default)]
pub(crate) struct Table {
    rows: BTreeMap<EntityId, Entity>,
    /// The roles under which each entity is indexed.
    indexed: BTreeMap<EntityId, u16>,
    sets: [BTreeSet<EntityId>; ROLES.len()],
    /// Those handed out to be changed since the index was last right.
    dirty: Vec<EntityId>,
    /// All of them were handed out.
    all_dirty: bool,
    /// Those that came, went or were handed out since [`Table::take_changed`].
    changed: Vec<EntityId>,
    /// Where each is, for [`Table::near`].
    sections: near::Sections,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "called as the map of entities that it stands for"
)]
impl Table {
    pub(crate) fn insert(&mut self, id: EntityId, entity: Entity) {
        self.rows.insert(id, entity);
        self.changed.push(id);
        self.reindex(id);
    }

    pub(crate) fn remove(&mut self, id: &EntityId) -> Option<Entity> {
        let gone = self.rows.remove(id);
        self.changed.push(*id);
        self.reindex(*id);
        gone
    }

    pub(crate) fn get(&self, id: &EntityId) -> Option<&Entity> {
        self.rows.get(id)
    }

    pub(crate) fn get_mut(&mut self, id: &EntityId) -> Option<&mut Entity> {
        let entity = self.rows.get_mut(id)?;
        if self.dirty.last() != Some(id) {
            self.dirty.push(*id);
        }
        Some(entity)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub(crate) fn iter(&self) -> btree_map::Iter<'_, EntityId, Entity> {
        self.rows.iter()
    }

    /// The entities that have `role`, in the order of their IDs.
    pub(crate) fn with(&mut self, role: Role) -> Vec<EntityId> {
        self.refresh();
        let ids: Vec<EntityId> = self.sets[role as usize].iter().copied().collect();
        debug_assert!(
            ids.iter().eq(self
                .rows
                .iter()
                .filter(|(_, e)| role.holds(e))
                .map(|(id, _)| id)),
            "the index of {role:?} is behind the entities"
        );
        ids
    }

    /// As [`Table::with`], for a caller that may not change the table: it looks at those
    /// handed out since the index was last right.
    pub(crate) fn peek(&self, role: Role) -> Vec<EntityId> {
        let holds = |id: &EntityId| self.rows.get(id).is_some_and(|e| role.holds(e));
        if self.all_dirty {
            return self.rows.keys().copied().filter(holds).collect();
        }
        let mut ids: Vec<EntityId> = self.sets[role as usize].iter().copied().collect();
        ids.extend(&self.dirty);
        ids.sort_unstable();
        ids.dedup();
        ids.retain(holds);
        ids
    }

    /// One entity, to change what no [`Role`] reads and no plugin, such as which values
    /// tracking has sent. What is changed here is not published (module `reads`).
    pub(crate) fn get_mut_in_place(&mut self, id: &EntityId) -> Option<&mut Entity> {
        self.rows.get_mut(id)
    }

    /// How many entities have `role`.
    pub(crate) fn count(&mut self, role: Role) -> usize {
        self.refresh();
        self.sets[role as usize].len()
    }

    /// Those that came, went or were handed out to be changed since the last call, in any
    /// order and perhaps more than once. The tick publishes them (module `reads`).
    pub(crate) fn take_changed(&mut self) -> Vec<EntityId> {
        self.refresh();
        std::mem::take(&mut self.changed)
    }

    fn refresh(&mut self) {
        if std::mem::take(&mut self.all_dirty) {
            self.dirty.clear();
            self.dirty.extend(self.rows.keys());
        }
        let mut dirty = std::mem::take(&mut self.dirty);
        while let Some(id) = dirty.pop() {
            self.changed.push(id);
            self.reindex(id);
        }
        // The buffer is kept, so that a tick does not allocate it again.
        self.dirty = dirty;
    }

    fn reindex(&mut self, id: EntityId) {
        let entity = self.rows.get(&id);
        self.sections.set(id, entity);
        let now = entity.map_or(0, roles_of);
        let before = self.indexed.get(&id).copied().unwrap_or(0);
        if now == before {
            return;
        }
        for (set, bit) in self.sets.iter_mut().zip(0..) {
            match (before >> bit & 1, now >> bit & 1) {
                (0, 1) => set.insert(id),
                (1, 0) => set.remove(&id),
                _ => false,
            };
        }
        if now == 0 {
            self.indexed.remove(&id);
        } else {
            self.indexed.insert(id, now);
        }
    }
}

impl<'a> IntoIterator for &'a Table {
    type Item = (&'a EntityId, &'a Entity);
    type IntoIter = btree_map::Iter<'a, EntityId, Entity>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut Table {
    type Item = (&'a EntityId, &'a mut Entity);
    type IntoIter = btree_map::IterMut<'a, EntityId, Entity>;

    fn into_iter(self) -> Self::IntoIter {
        self.all_dirty = true;
        self.rows.iter_mut()
    }
}

mod entity;
mod measured;
mod near;
mod worlds;
pub(crate) use entity::Entity;
pub use measured::MeasuredEntities;
pub(crate) use worlds::Tables;

#[cfg(test)]
mod tests;
