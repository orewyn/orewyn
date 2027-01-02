//! Host handles: what plugins hold instead of entity IDs.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use orewyn_contracts::contracts::{Handle, HandleCheck};

use crate::kernel::store::EntityId;

/// A handle that is never live.
const DEAD: Handle = Handle {
    slot: u32::MAX,
    generation: 0,
};

thread_local! {
    static SEALED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work`. While it is `sealed`, a debug build stops when this thread issues a new
/// handle: a step of a world only looks them up, because the order of new handles would
/// depend on which world runs first.
pub(crate) fn sealed<T>(sealed: bool, work: impl FnOnce() -> T) -> T {
    let before = SEALED.replace(sealed);
    let out = work();
    SEALED.set(before);
    out
}

/// What a handle refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A player, as an entity.
    Entity(EntityId),
    /// A world, by its ID.
    World(String),
}

#[derive(Debug, Default)]
struct Table {
    /// The generation of each slot, and what it refers to now.
    slots: Vec<(u32, Option<Target>)>,
    free: Vec<u32>,
    by_entity: BTreeMap<EntityId, u32>,
    by_world: BTreeMap<String, u32>,
}

impl Table {
    /// The handle of `slot` as it is now.
    fn handle(&self, slot: u32) -> Handle {
        let generation = self.slots.get(slot as usize).map_or(0, |s| s.0);
        Handle { slot, generation }
    }

    fn issue(&mut self, target: Target) -> Handle {
        debug_assert!(
            !SEALED.get(),
            "a step of a world issued a handle for {target:?}"
        );
        let slot = self.free.pop().unwrap_or_else(|| {
            self.slots.push((0, None));
            u32::try_from(self.slots.len().saturating_sub(1)).unwrap_or(u32::MAX)
        });
        let mut generation = 0;
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.1 = Some(target);
            generation = s.0;
        }
        Handle { slot, generation }
    }

    fn end(&mut self, slot: u32) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.0 = s.0.wrapping_add(1);
            s.1 = None;
        }
        self.free.push(slot);
    }
}

/// The handle table, shared between the kernel thread and the registry.
#[derive(Debug, Clone, Default)]
pub struct SharedHandles(Arc<RwLock<Table>>);

impl SharedHandles {
    /// An empty table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The handle of an entity, issuing one the first time.
    #[must_use]
    pub fn ensure(&self, entity: EntityId) -> Handle {
        let Ok(mut t) = self.0.write() else {
            return DEAD;
        };
        if let Some(&slot) = t.by_entity.get(&entity) {
            return t.handle(slot);
        }
        let h = t.issue(Target::Entity(entity));
        t.by_entity.insert(entity, h.slot);
        h
    }

    /// The handle of an entity, or one that is not live when it has none. It issues nothing,
    /// so that a reader of an old view cannot give a handle to an entity that is gone.
    #[must_use]
    pub(crate) fn of(&self, entity: EntityId) -> Handle {
        let Ok(t) = self.0.read() else { return DEAD };
        t.by_entity
            .get(&entity)
            .map_or(DEAD, |&slot| t.handle(slot))
    }

    /// Ends the handle of an entity: old copies of it become stale.
    pub fn release(&self, entity: EntityId) {
        let Ok(mut t) = self.0.write() else { return };
        if let Some(slot) = t.by_entity.remove(&entity) {
            t.end(slot);
        }
    }

    /// The handle of a world, issuing one the first time.
    #[must_use]
    pub fn ensure_world(&self, id: &str) -> Handle {
        let Ok(mut t) = self.0.write() else {
            return DEAD;
        };
        if let Some(&slot) = t.by_world.get(id) {
            return t.handle(slot);
        }
        let h = t.issue(Target::World(id.to_owned()));
        t.by_world.insert(id.to_owned(), h.slot);
        h
    }

    /// Ends the handle of a world.
    pub fn release_world(&self, id: &str) {
        let Ok(mut t) = self.0.write() else { return };
        if let Some(slot) = t.by_world.remove(id) {
            t.end(slot);
        }
    }

    /// What a live handle refers to.
    #[must_use]
    pub fn target(&self, handle: Handle) -> Option<Target> {
        self.with_target(handle, Target::clone)
    }

    /// Looks at what a live handle refers to, without copying it: a world's ID is a `String`.
    /// `look` runs under the lock of the table, so it must not ask the table again.
    pub(crate) fn with_target<R>(
        &self,
        handle: Handle,
        look: impl FnOnce(&Target) -> R,
    ) -> Option<R> {
        let t = self.0.read().ok()?;
        let (generation, target) = t.slots.get(handle.slot as usize)?;
        (*generation == handle.generation)
            .then_some(target.as_ref())
            .flatten()
            .map(look)
    }

    /// The entity of a live player handle.
    #[must_use]
    pub fn resolve(&self, handle: Handle) -> Option<EntityId> {
        match self.target(handle)? {
            Target::Entity(e) => Some(e),
            Target::World(_) => None,
        }
    }

    /// The ID of the world of a live world handle.
    #[must_use]
    pub fn resolve_world(&self, handle: Handle) -> Option<String> {
        match self.target(handle)? {
            Target::World(w) => Some(w),
            Target::Entity(_) => None,
        }
    }
}

impl HandleCheck for SharedHandles {
    fn is_valid(&self, handle: Handle) -> bool {
        self.with_target(handle, |_| ()).is_some()
    }
}
