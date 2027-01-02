//! A value that the tick and the plugins share.

use std::collections::BTreeSet;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use super::super::mark::Mark;
use crate::kernel::store::EntityId;

/// What the kernel changes and plugins read, without a copy each tick.
#[derive(Default)]
pub struct Shared<T>(Arc<Cell<T>>);

#[derive(Default)]
struct Cell<T> {
    value: Mutex<T>,
    /// Whether the player is named in `changes` already.
    named: AtomicBool,
    /// Whose value it is, and who hears of its changes.
    of: OnceLock<(EntityId, Arc<Changes>)>,
}

/// The players whose progress changed since a publication last looked.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    players: Mutex<BTreeSet<EntityId>>,
    mark: Mark,
}

impl Changes {
    pub(crate) fn marking(mark: &Mark) -> Self {
        Self {
            players: Mutex::default(),
            mark: mark.clone(),
        }
    }

    pub(crate) fn name(&self, player: EntityId) {
        let mut players = self.players.lock().unwrap_or_else(PoisonError::into_inner);
        players.insert(player);
        self.mark.set();
    }

    pub(crate) fn take(&self) -> BTreeSet<EntityId> {
        std::mem::take(&mut self.players.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The value, held. A change names its player, a read does not.
pub struct Held<'a, T> {
    value: MutexGuard<'a, T>,
    cell: &'a Cell<T>,
}

impl<T> Deref for Held<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T> DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        if let Some((player, changes)) = self.cell.of.get()
            && !self.cell.named.swap(true, Ordering::AcqRel)
        {
            changes.name(*player);
        }
        &mut self.value
    }
}

impl<T> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

impl<T> Shared<T> {
    /// Takes `value` over.
    pub fn new(value: T) -> Self {
        Self(Arc::new(Cell {
            value: Mutex::new(value),
            named: AtomicBool::new(false),
            of: OnceLock::new(),
        }))
    }

    /// The value. Held for one read or one change.
    pub fn lock(&self) -> Held<'_, T> {
        Held {
            value: self.0.value.lock().unwrap_or_else(PoisonError::into_inner),
            cell: &self.0,
        }
    }

    /// Names `player` in `changes` at each change from now on, and now.
    pub(crate) fn watch(&self, player: EntityId, changes: &Arc<Changes>) {
        let _ = self.0.of.set((player, Arc::clone(changes)));
        changes.name(player);
    }
}

impl<T> Held<'_, T> {
    /// The value for a publication, which names no one: the next change names the player
    /// again.
    pub(crate) fn publication(&mut self) -> &mut T {
        self.cell.named.store(false, Ordering::Release);
        &mut self.value
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
