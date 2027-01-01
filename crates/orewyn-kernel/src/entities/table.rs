//! The entities of one world by ID ([`Tables`] holds one for each), and for each role that a step of the tick asks for, the IDs of those
//! that have it ([ADR-0551](../../../../docs/adr/ADR-0551-entities-indexed-by-role.md)).
//!
//! An entity that is handed out to be changed is looked at again before the next answer, so no
//! caller keeps the index.

use std::collections::{BTreeMap, BTreeSet, btree_map};
use std::sync::{Mutex, MutexGuard, PoisonError};

use orewyn_shared::world::mobs::MobMind;
use uuid::Uuid;

use crate::kernel::store::EntityId;

/// The minds of the vanilla mobs that act.
pub(crate) type Minds = BTreeMap<EntityId, Box<dyn MobMind>>;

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
    by_uuid: BTreeMap<Uuid, EntityId>,
    minds: Mutex<Minds>,
    /// Those that came or went while the table is away from [`Tables`].
    moved: Option<Vec<EntityId>>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "called as the map of entities that it stands for"
)]
impl Table {
    pub(crate) fn insert(&mut self, id: EntityId, entity: Entity) {
        self.by_uuid.insert(entity.uuid, id);
        self.rows.insert(id, entity);
        self.note_moved(id);
        self.changed.push(id);
        self.reindex(id);
    }

    pub(crate) fn remove(&mut self, id: &EntityId) -> Option<Entity> {
        let gone = self.rows.remove(id);
        if let Some(entity) = &gone
            && self.by_uuid.get(&entity.uuid) == Some(id)
        {
            self.by_uuid.remove(&entity.uuid);
        }
        self.note_moved(*id);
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

    /// The entity with `uuid`.
    pub(crate) fn id_of(&self, uuid: Uuid) -> Option<EntityId> {
        self.by_uuid.get(&uuid).copied()
    }

    /// The minds. Only the tick thread reads them; the lock makes the state shareable.
    pub(crate) fn minds(&self) -> MutexGuard<'_, Minds> {
        self.minds.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn minds_mut(&mut self) -> &mut Minds {
        self.minds.get_mut().unwrap_or_else(PoisonError::into_inner)
    }

    fn note_moved(&mut self, id: EntityId) {
        if let Some(moved) = &mut self.moved {
            moved.push(id);
        }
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
mod role;
mod worlds;
pub(crate) use entity::Entity;
pub use measured::MeasuredEntities;
pub(crate) use role::Role;
use role::{ROLES, roles_of};
pub(crate) use worlds::Tables;

#[cfg(test)]
mod tests;
