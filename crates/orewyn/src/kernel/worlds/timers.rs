//! The timers of `host:schedule`: what each plugin copy runs later
//! ([ADR i0506](../../../../../docs/adr/i0506-plugin-timers.md)).

use std::collections::{BTreeMap, BTreeSet};

use super::{Sender, Worlds, lock_err};

/// Most timers of one plugin in one world, or at instance scope.
const MAX_TIMERS: usize = 1024;
/// The longest name, in bytes.
const MAX_NAME: usize = 256;

/// Who owns a timer: plugin ID and world, empty at instance scope. The region copies of a
/// world share its timers, because what a timer is about moves between regions.
pub(crate) type Owner = (String, String);

#[derive(Debug, Clone, Copy)]
struct Timer {
    due: u64,
    /// The ticks between two runs; `None` runs once.
    every: Option<u32>,
}

/// The pending timers, by owner and by the tick they are due.
///
/// `ponytail:` held in memory, so a restart of the instance forgets them; upgrade path: save
/// them with the worlds.
#[derive(Debug, Default)]
pub(super) struct TimerBooks {
    /// The tick that runs.
    now: u64,
    owners: BTreeMap<Owner, BTreeMap<String, Timer>>,
    due: BTreeSet<(u64, Owner, String)>,
}

impl TimerBooks {
    fn put(&mut self, owner: Owner, name: String, timer: Timer) {
        self.due.insert((timer.due, owner.clone(), name.clone()));
        let old = self.owners.entry(owner.clone()).or_default();
        if let Some(old) = old.insert(name.clone(), timer)
            && old.due != timer.due
        {
            self.due.remove(&(old.due, owner, name));
        }
    }

    fn remove(&mut self, owner: &Owner, name: &str) -> bool {
        let Some(timers) = self.owners.get_mut(owner) else {
            return false;
        };
        let Some(old) = timers.remove(name) else {
            return false;
        };
        if timers.is_empty() {
            self.owners.remove(owner);
        }
        self.due.remove(&(old.due, owner.clone(), name.to_owned()));
        true
    }

    /// Takes what is due, in the order of tick, owner and name, and sets the repeats again.
    fn fire(&mut self) -> Vec<(Owner, String)> {
        let mut fired = Vec::new();
        while self.due.first().is_some_and(|(at, ..)| *at <= self.now) {
            let Some((_, owner, name)) = self.due.pop_first() else {
                break;
            };
            let every = self
                .owners
                .get(&owner)
                .and_then(|t| t.get(&name))
                .and_then(|t| t.every);
            match every {
                Some(ticks) => {
                    let due = self.now + u64::from(ticks);
                    self.put(owner.clone(), name.clone(), Timer { due, every });
                }
                None => {
                    self.remove(&owner, &name);
                }
            }
            fired.push((owner, name));
        }
        fired
    }

    fn owners_where(&self, gone: impl Fn(&Owner) -> bool) -> Vec<Owner> {
        self.owners.keys().filter(|o| gone(o)).cloned().collect()
    }

    fn take(&mut self, owner: &Owner) -> BTreeMap<String, Timer> {
        let timers = self.owners.remove(owner).unwrap_or_default();
        for (name, t) in &timers {
            self.due.remove(&(t.due, owner.clone(), name.clone()));
        }
        timers
    }
}

fn owner(by: &Sender<'_>) -> Owner {
    let world = by.world.unwrap_or_default().to_owned();
    (by.plugin.to_owned(), world)
}

impl Worlds {
    /// Sets a timer of the calling copy, in place of one of the same name. A repeat that
    /// already runs at this period keeps its ticks, so that the `start` of a new region copy
    /// or of a reloaded one does not put it off.
    ///
    /// # Errors
    ///
    /// No ticks, a name that is too long, or too many timers.
    pub(crate) fn schedule(
        &self,
        by: &Sender<'_>,
        name: &str,
        ticks: u32,
        repeat: bool,
    ) -> Result<(), String> {
        if ticks == 0 {
            return Err("a timer waits at least 1 tick".to_owned());
        }
        if name.len() > MAX_NAME {
            return Err(format!("a timer name is at most {MAX_NAME} bytes"));
        }
        let mut books = self.timers.lock().map_err(|_| lock_err())?;
        let owner = owner(by);
        let full = books
            .owners
            .get(&owner)
            .is_some_and(|t| t.len() >= MAX_TIMERS && !t.contains_key(name));
        if full {
            return Err(format!("a copy has at most {MAX_TIMERS} timers"));
        }
        let every = repeat.then_some(ticks);
        let runs = books
            .owners
            .get(&owner)
            .and_then(|t| t.get(name))
            .is_some_and(|t| every.is_some() && t.every == every);
        if runs {
            return Ok(());
        }
        let timer = Timer {
            due: books.now + u64::from(ticks),
            every,
        };
        books.put(owner, name.to_owned(), timer);
        Ok(())
    }

    /// Removes a timer of the calling copy; whether there was one.
    ///
    /// # Errors
    ///
    /// When the timers cannot be reached.
    pub(crate) fn unschedule(&self, by: &Sender<'_>, name: &str) -> Result<bool, String> {
        let mut books = self.timers.lock().map_err(|_| lock_err())?;
        Ok(books.remove(&owner(by), name))
    }

    /// Tells the timers which tick runs.
    pub(crate) fn set_timer_tick(&self, tick: u64) {
        if let Ok(mut books) = self.timers.lock() {
            books.now = tick;
        }
    }

    /// The timers that are due in this tick.
    pub(crate) fn fire_timers(&self) -> Vec<(Owner, String)> {
        self.timers.lock().map(|mut b| b.fire()).unwrap_or_default()
    }

    /// Forgets the timers of the owners that `gone` names.
    pub(crate) fn drop_timers(&self, gone: impl Fn(&Owner) -> bool) {
        if let Ok(mut books) = self.timers.lock() {
            for owner in books.owners_where(gone) {
                books.take(&owner);
            }
        }
    }
}

#[cfg(test)]
mod tests;
