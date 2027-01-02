//! What the steps of the simulation do to the store and the handle table, kept in a list
//! for each world until the step ends, so that two worlds can do it at the same time
//! ([ADR-0587](../../../../docs/adr/ADR-0587-worlds-take-entity-ids-from-a-stock.md)).
//!
//! Outside a step every call goes to the store at once.

use std::collections::{BTreeMap, VecDeque};

use crate::kernel::handles::SharedHandles;
use crate::kernel::store::{EntityId, Store, StoreError};
use crate::kernel::tick::world::Held;

mod split;
#[cfg(test)]
mod tests;

/// The fewest IDs that a world holds.
const STOCK: usize = 16;

#[derive(Debug)]
enum Op {
    Spawn(EntityId),
    Set(EntityId, String, Vec<u8>),
    Despawn(EntityId),
    Release(EntityId),
}

#[derive(Debug, Default)]
struct World {
    /// IDs that the tick thread reserved for this world.
    stock: VecDeque<EntityId>,
    /// The most IDs that the world has used in one tick.
    most: usize,
    /// How many it has used in this tick.
    used: usize,
    ops: Vec<Op>,
    /// What the step that runs does outside the world.
    held: Vec<Held>,
}

/// The stocks of IDs and the waiting changes, by world.
#[derive(Debug, Default)]
pub(crate) struct Staged {
    worlds: BTreeMap<String, World>,
    /// The loaded worlds of this tick, in order.
    order: Vec<String>,
    /// The last ID of the store when the step that runs began; `None` outside a step.
    base: Option<u64>,
    /// The highest ID that the step that runs took past a stock.
    high: u64,
    /// How many each place took past its stock in the step that runs.
    past: Vec<u64>,
    /// Whether the step that runs, or the last one, called a plugin.
    pub(crate) called: bool,
}

impl Staged {
    /// Fills the stock of each world, on the tick thread before the steps of a tick.
    ///
    /// With one world no stock is kept, so that it numbers things as the store does.
    pub(crate) fn fill<'a>(&mut self, store: &mut Store, worlds: impl Iterator<Item = &'a String>) {
        self.order = worlds.cloned().collect();
        self.worlds
            .retain(|name, _| self.order.binary_search(name).is_ok());
        let several = self.order.len() > 1;
        for name in &self.order {
            let world = self.worlds.entry(name.clone()).or_default();
            world.most = world.most.max(std::mem::take(&mut world.used));
            if several {
                while world.stock.len() < world.most.max(STOCK) {
                    world.stock.push_back(store.reserve());
                }
            } else {
                world.stock.clear();
            }
        }
    }

    /// A step starts: what it does to the store waits from now on.
    pub(crate) fn begin(&mut self, store: &Store) {
        self.base = Some(store.next);
        self.high = store.next;
        self.called = false;
    }

    /// The step ends: the lists go into the store, in the order of the worlds. Handles go
    /// back in that order too, because the next handle takes the last free slot.
    pub(crate) fn apply(&mut self, store: &mut Store, handles: &SharedHandles) {
        self.base = None;
        store.next = store.next.max(self.high);
        self.past.clear();
        for world in self.worlds.values_mut() {
            for op in world.ops.drain(..) {
                match op {
                    Op::Spawn(id) => store.enter(id),
                    // Checked when it was asked for.
                    Op::Set(id, component, row) => drop(store.set(id, &component, &row)),
                    Op::Despawn(id) => drop(store.despawn(id)),
                    Op::Release(id) => handles.release(id),
                }
            }
        }
    }

    /// Keeps `held` for a world until the step ends. Outside a step it comes back, for the
    /// caller to carry out at once.
    pub(crate) fn hold(&mut self, world: &str, held: Held) -> Option<Held> {
        if self.base.is_none() {
            return Some(held);
        }
        self.world(world).held.push(held);
        None
    }

    /// What the step that ended held, in the order of the worlds.
    pub(crate) fn take_held(&mut self) -> Vec<(String, Held)> {
        let mut all = Vec::new();
        for (name, world) in &mut self.worlds {
            all.extend(world.held.drain(..).map(|held| (name.clone(), held)));
        }
        all
    }

    /// A new entity of a world. It comes from the stock of the world; a world that has used
    /// its stock up takes every n-th ID past the last one of the step, where n counts the
    /// worlds, so no world depends on what another one takes.
    pub(crate) fn spawn(&mut self, store: &mut Store, world: &str) -> EntityId {
        let Some(base) = self.base else {
            return store.spawn();
        };
        let worlds = self.order.len();
        // With several worlds, those that are not loaded share one place past the others.
        let (place, stride) = if worlds > 1 {
            let found = self.order.iter().position(|w| w == world);
            (found.unwrap_or(worlds), worlds + 1)
        } else {
            (0, 1)
        };
        let (past, high) = (&mut self.past, &mut self.high);
        let mine = self.worlds.entry(world.to_owned()).or_default();
        mine.used += 1;
        let id = mine.stock.pop_front().unwrap_or_else(|| {
            past.resize(past.len().max(place + 1), 0);
            let taken = past.get_mut(place).map_or(0, |n| {
                *n += 1;
                *n - 1
            });
            let id = base + 1 + place as u64 + taken * stride as u64;
            *high = (*high).max(id);
            EntityId(id)
        });
        self.ops(world).push(Op::Spawn(id));
        id
    }

    fn world(&mut self, world: &str) -> &mut World {
        self.worlds.entry(world.to_owned()).or_default()
    }

    fn ops(&mut self, world: &str) -> &mut Vec<Op> {
        &mut self.world(world).ops
    }

    /// [`Store::despawn`], for an entity of a world.
    pub(crate) fn despawn(&mut self, store: &mut Store, world: &str, id: EntityId) {
        if self.base.is_some() {
            self.ops(world).push(Op::Despawn(id));
        } else {
            store.despawn(id);
        }
    }

    /// [`SharedHandles::release`], for an entity of a world.
    pub(crate) fn release(&mut self, handles: &SharedHandles, world: &str, id: EntityId) {
        if self.base.is_some() {
            self.ops(world).push(Op::Release(id));
        } else {
            handles.release(id);
        }
    }

    /// [`Store::set`], for an entity of a world.
    pub(crate) fn set(
        &mut self,
        store: &mut Store,
        world: &str,
        (id, component): (EntityId, &str),
        row: &[u8],
    ) -> Result<(), StoreError> {
        if self.base.is_none() {
            return store.set(id, component, row);
        }
        let pending = self.worlds.get(world).map_or(&[][..], |w| &w.ops);
        let exists = pending
            .iter()
            .rev()
            .find_map(|op| match op {
                Op::Spawn(e) if *e == id => Some(true),
                Op::Despawn(e) if *e == id => Some(false),
                _ => None,
            })
            .unwrap_or_else(|| store.exists(id));
        if !exists {
            return Err(StoreError::NoEntity(id));
        }
        store.check(component, row)?;
        self.ops(world)
            .push(Op::Set(id, component.to_owned(), row.to_vec()));
        Ok(())
    }

    /// [`Store::get`], with what the step itself wrote.
    pub(crate) fn get<'a>(
        &'a self,
        store: &'a Store,
        world: &str,
        (id, component): (EntityId, &str),
    ) -> Option<&'a [u8]> {
        let ops = self.worlds.get(world).map_or(&[][..], |w| &w.ops);
        let pending = ops.iter().rev().find_map(|op| match op {
            Op::Set(e, name, row) if *e == id && name == component => Some(Some(row.as_slice())),
            Op::Despawn(e) if *e == id => Some(None),
            _ => None,
        });
        pending.unwrap_or_else(|| store.get(id, component))
    }

    /// Every component of an entity by name, with what the step itself wrote.
    pub(crate) fn rows_of<'a>(
        &'a self,
        store: &'a Store,
        world: &str,
        id: EntityId,
    ) -> BTreeMap<&'a str, &'a [u8]> {
        let mut rows: BTreeMap<&str, &[u8]> = store.rows_of(id).collect();
        for op in self.worlds.get(world).map_or(&[][..], |w| &w.ops) {
            match op {
                Op::Set(e, component, row) if *e == id => {
                    rows.insert(component, row);
                }
                Op::Despawn(e) if *e == id => rows.clear(),
                _ => {}
            }
        }
        rows
    }
}
