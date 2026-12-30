//! One [`Table`] for each world, so that a step reads only its world's entities and a world's
//! can be handed away as one value.

use crate::kernel::grid::Columns;
use std::collections::BTreeMap;

use orewyn_shared::world::physics::Aabb;

use super::{Entity, Role, Table};
use crate::kernel::store::EntityId;

/// The entities of all worlds. What visits all of them goes by the name of the world, then by
/// ID.
#[derive(Debug, Default)]
pub(crate) struct Tables {
    /// The table of each world, in its slot.
    slotted: Vec<Table>,
    /// The slot of each world.
    slots: BTreeMap<String, usize>,
    /// The slots of the worlds that are gone.
    free: Vec<usize>,
    /// The slot that holds each entity. It stays as it is while a table is away, so that
    /// taking one out and putting it back reads no row.
    at: BTreeMap<EntityId, usize>,
    /// What [`Table::take_changed`] still had of the tables of worlds that are gone.
    left: Vec<EntityId>,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "called as the map of entities that it stands for"
)]
impl Tables {
    /// Adds `entity` to the table of its world.
    pub(crate) fn insert(&mut self, id: EntityId, entity: Entity) {
        let slot = self.slot_of(entity.world());
        if let Some(before) = self.at.insert(id, slot)
            && before != slot
        {
            self.slotted[before].remove(&id);
        }
        self.slotted[slot].insert(id, entity);
    }

    pub(crate) fn remove(&mut self, id: &EntityId) -> Option<Entity> {
        let slot = self.at.remove(id)?;
        self.slotted[slot].remove(id)
    }

    /// Moves the row of `id` to the table of `world`.
    pub(crate) fn move_to(&mut self, id: EntityId, world: &str) {
        if self.get(&id).is_none_or(|e| e.world() == world) {
            return;
        }
        if let Some(mut entity) = self.remove(&id) {
            entity.set_world(world);
            self.insert(id, entity);
        }
    }

    pub(crate) fn get(&self, id: &EntityId) -> Option<&Entity> {
        self.slotted.get(self.holding(id)?)?.get(id)
    }

    pub(crate) fn get_mut(&mut self, id: &EntityId) -> Option<&mut Entity> {
        let slot = self.holding(id)?;
        self.slotted.get_mut(slot)?.get_mut(id)
    }

    pub(crate) fn contains_key(&self, id: &EntityId) -> bool {
        self.get(id).is_some()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&EntityId, &Entity)> {
        self.slots.values().flat_map(|&slot| &self.slotted[slot])
    }

    pub(crate) fn values(&self) -> impl Iterator<Item = &Entity> {
        self.iter().map(|(_, e)| e)
    }

    /// The entities of `world`, in the order of their IDs.
    pub(crate) fn of(&self, world: &str) -> impl Iterator<Item = (&EntityId, &Entity)> {
        let table = self.slots.get(world).map(|&slot| &self.slotted[slot]);
        table.into_iter().flatten()
    }

    /// The entities of `world` that may touch `area`, in the order of their IDs
    /// ([`Table::near`]).
    pub(crate) fn near(&mut self, world: &str, area: &Aabb) -> Vec<EntityId> {
        let slot = self.slots.get(world);
        slot.map_or_else(Vec::new, |&slot| self.slotted[slot].near(area))
    }

    /// One entity, to change what [`Table::get_mut_in_place`] may.
    pub(crate) fn get_mut_in_place(&mut self, id: &EntityId) -> Option<&mut Entity> {
        let slot = self.holding(id)?;
        self.slotted.get_mut(slot)?.get_mut_in_place(id)
    }

    /// The entities of `world` in the columns of blocks `columns` ([`Table::in_columns`]).
    pub(crate) fn in_columns(&mut self, world: &str, columns: &Columns) -> Vec<EntityId> {
        let slot = self.slots.get(world);
        slot.map_or_else(Vec::new, |&slot| self.slotted[slot].in_columns(columns))
    }

    /// As [`Tables::in_columns`], for a caller that may not change the tables.
    pub(crate) fn peek_columns(&self, world: &str, columns: &Columns) -> Vec<EntityId> {
        let slot = self.slots.get(world);
        slot.map_or_else(Vec::new, |&slot| self.slotted[slot].peek_columns(columns))
    }

    /// How many entities of all worlds have `role`.
    pub(crate) fn count(&mut self, role: Role) -> usize {
        let slots = self.slots.values();
        slots.map(|&slot| self.slotted[slot].count(role)).sum()
    }

    /// The entities of all worlds that have `role`.
    pub(crate) fn with(&mut self, role: Role) -> Vec<EntityId> {
        let mut ids = Vec::new();
        for &slot in self.slots.values() {
            ids.append(&mut self.slotted[slot].with(role));
        }
        ids
    }

    /// The entities of `world` that have `role`, in the order of their IDs.
    pub(crate) fn with_in(&mut self, world: &str, role: Role) -> Vec<EntityId> {
        let slot = self.slots.get(world);
        slot.map_or_else(Vec::new, |&slot| self.slotted[slot].with(role))
    }

    /// As [`Tables::with`], for a caller that may not change the tables.
    pub(crate) fn peek(&self, role: Role) -> Vec<EntityId> {
        let slots = self.slots.values();
        slots
            .flat_map(|&slot| self.slotted[slot].peek(role))
            .collect()
    }

    /// Those that came, went or were handed out in any world since the last call, in any
    /// order and perhaps more than once.
    pub(crate) fn take_changed(&mut self) -> Vec<EntityId> {
        let mut changed = std::mem::take(&mut self.left);
        for &slot in self.slots.values() {
            changed.append(&mut self.slotted[slot].take_changed());
        }
        changed
    }

    /// Hands out the table of `world`. Until [`Tables::put`], its entities are not found.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the split of the kernel by world, issue 1651")
    )]
    pub(crate) fn take(&mut self, world: &str) -> Table {
        let slot = self.slot_of(world);
        std::mem::take(&mut self.slotted[slot])
    }

    /// Takes back what [`Tables::take`] handed out.
    ///
    /// `ponytail:` it must hold the same entities, because nothing tells `at` of others.
    /// Upgrade path: the table lists what came and went while it was away (issue 1651).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the split of the kernel by world, issue 1651")
    )]
    pub(crate) fn put(&mut self, world: &str, table: Table) {
        let slot = self.slot_of(world);
        self.slotted[slot] = table;
    }

    /// Frees the slot of a world that is gone and holds nothing.
    pub(crate) fn forget(&mut self, world: &str) {
        let empty = |slot: &usize| self.slotted[*slot].is_empty();
        if self.slots.get(world).is_some_and(empty)
            && let Some(slot) = self.slots.remove(world)
        {
            self.left.append(&mut self.slotted[slot].take_changed());
            self.slotted[slot] = Table::default();
            self.free.push(slot);
        }
    }

    /// The slot to look for `id` in. With one table there is nothing to choose, so a look up
    /// costs what it cost with one map.
    fn holding(&self, id: &EntityId) -> Option<usize> {
        if self.slotted.len() == 1 {
            return Some(0);
        }
        self.at.get(id).copied()
    }

    fn slot_of(&mut self, world: &str) -> usize {
        if let Some(&slot) = self.slots.get(world) {
            return slot;
        }
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slotted.push(Table::default());
            self.slotted.len() - 1
        });
        self.slots.insert(world.to_owned(), slot);
        slot
    }
}

impl<'a> IntoIterator for &'a Tables {
    type Item = (&'a EntityId, &'a Entity);
    type IntoIter = Box<dyn Iterator<Item = Self::Item> + 'a>;

    fn into_iter(self) -> Self::IntoIter {
        Box::new(self.iter())
    }
}
