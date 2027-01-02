//! The listeners and the vibrations of `host:vibrations` on their way from the plugin to
//! the kernel
//! ([ADR-0677](../../../../docs/adr/ADR-0694-a-kernel-service-for-vibrations.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::db;
use orewyn_shared::world::vibrations::{
    Emitted, Listener, MAX_EMITTED, MAX_LISTEN_RANGE, MAX_LISTENERS,
};

use super::{Sender, Worlds, lock_err};
use orewyn_contracts::contracts::Handle;

/// The largest list of one call, in bytes.
const MAX_BYTES: usize = 1 << 17;

/// What a plugin did to its listeners.
#[derive(Debug)]
pub(crate) enum EarChange {
    Set { world: String, listener: Listener },
    Remove,
}

#[derive(Debug, Default)]
pub(super) struct EarBooks {
    /// The numbers that each plugin has a listener under, to hold the limit.
    held: BTreeMap<String, BTreeSet<u32>>,
    /// Not yet seen by the kernel, by plugin and number: the last change of a listener
    /// is the one that counts, so there are no more than the plugin has listeners.
    changes: BTreeMap<(String, u32), EarChange>,
    /// What each plugin made since the kernel last looked, with its world.
    emitted: BTreeMap<String, Vec<(String, Emitted)>>,
}

fn list<T: db::Wire>(bytes: &[u8]) -> Result<Vec<T>, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("the list of one call is at most {MAX_BYTES} bytes"));
    }
    db::decode(bytes).ok_or_else(|| "the list is not valid".to_owned())
}

impl Worlds {
    /// Sets listeners in a world: all of them or none.
    ///
    /// # Errors
    ///
    /// A range that no listener has, or more listeners of the plugin than
    /// [`MAX_LISTENERS`].
    pub fn set_listeners(
        &self,
        by: &Sender<'_>,
        world: Handle,
        bytes: &[u8],
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let listeners: Vec<Listener> = list(bytes)?;
        let hears = |l: &Listener| (1..=MAX_LISTEN_RANGE).contains(&l.range);
        if !listeners.iter().all(hears) {
            return Err(format!("a range is 1 to {MAX_LISTEN_RANGE}"));
        }
        let mut books = self.ears.lock().map_err(|_| lock_err())?;
        let held = books.held.entry(by.plugin.to_owned()).or_default();
        let new: BTreeSet<u32> = listeners.iter().map(|l| l.id).collect();
        let more = new.difference(held).count();
        if held.len() + more > MAX_LISTENERS {
            return Err(format!("a plugin has at most {MAX_LISTENERS} listeners"));
        }
        held.extend(new);
        books.changes.extend(listeners.into_iter().map(|listener| {
            let world = world.clone();
            let key = (by.plugin.to_owned(), listener.id);
            (key, EarChange::Set { world, listener })
        }));
        Ok(())
    }

    /// Takes listeners away; a number with no listener is passed over.
    ///
    /// # Errors
    ///
    /// A list that is not one.
    pub fn remove_listeners(&self, by: &Sender<'_>, bytes: &[u8]) -> Result<(), String> {
        let ids: Vec<u32> = list(bytes)?;
        let mut books = self.ears.lock().map_err(|_| lock_err())?;
        for id in ids {
            let held = books.held.get_mut(by.plugin);
            if held.is_some_and(|h| h.remove(&id)) {
                let key = (by.plugin.to_owned(), id);
                books.changes.insert(key, EarChange::Remove);
            }
        }
        Ok(())
    }

    /// Makes vibrations in a world: all of them or none.
    ///
    /// # Errors
    ///
    /// A position that is not finite, or more than [`MAX_EMITTED`] of the plugin in one
    /// tick.
    pub fn emit_vibrations(
        &self,
        by: &Sender<'_>,
        world: Handle,
        bytes: &[u8],
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let emitted: Vec<Emitted> = list(bytes)?;
        let finite = |e: &Emitted| {
            let at: [f64; 3] = e.position.into();
            at.iter().all(|c| c.is_finite())
        };
        if !emitted.iter().all(finite) {
            return Err("a position is finite".to_owned());
        }
        let Ok(mut books) = self.ears.lock() else {
            return Err(lock_err());
        };
        let queued = books.emitted.entry(by.plugin.to_owned()).or_default();
        if queued.len() + emitted.len() > MAX_EMITTED {
            return Err(format!(
                "a plugin makes at most {MAX_EMITTED} vibrations a tick"
            ));
        }
        queued.extend(emitted.into_iter().map(|e| (world.clone(), e)));
        Ok(())
    }

    /// What plugins made since the last call, by plugin and then in the order of the calls.
    pub(crate) fn take_emitted(&self) -> Vec<(String, Emitted)> {
        let Ok(mut books) = self.ears.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut books.emitted)
            .into_values()
            .flatten()
            .collect()
    }

    /// The changes since the last call, in the order of plugin and number, so that they
    /// do not depend on which thread ran first.
    pub(crate) fn take_ear_changes(&self) -> BTreeMap<(String, u32), EarChange> {
        let Ok(mut books) = self.ears.lock() else {
            return BTreeMap::new();
        };
        std::mem::take(&mut books.changes)
    }

    /// Forgets the numbers of the listeners that the kernel dropped, and the changes of a
    /// plugin that is gone.
    pub(crate) fn forget_listeners(&self, gone: &[(String, u32)], plugin: Option<&str>) {
        let Ok(mut books) = self.ears.lock() else {
            return;
        };
        for (owner, id) in gone {
            if let Some(held) = books.held.get_mut(owner) {
                held.remove(id);
            }
        }
        if let Some(plugin) = plugin {
            books.held.remove(plugin);
            books.changes.retain(|(owner, _), _| owner != plugin);
            books.emitted.remove(plugin);
        }
    }
}
