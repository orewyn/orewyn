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
    /// The last call since the last commit for each owner, calling region and name: the
    /// timer to set, or `None` to cancel.
    pending: BTreeMap<(Owner, u64, String), Option<Timer>>,
}

impl TimerBooks {
    /// The timer as the calling region sees it: its own calls of this tick, then what was
    /// committed. It does not see the calls of other regions, which run at the same time.
    fn seen(&self, owner: &Owner, region: u64, name: &str) -> Option<Timer> {
        match self.pending.get(&(owner.clone(), region, name.to_owned())) {
            Some(timer) => *timer,
            None => self.owners.get(owner).and_then(|t| t.get(name)).copied(),
        }
    }

    /// The timers that the owner has, with those that the calling region has set since.
    fn held(&self, owner: &Owner, region: u64) -> usize {
        let committed = self.owners.get(owner);
        let new = self
            .pending
            .range((owner.clone(), region, String::new())..)
            .take_while(|((o, r, _), _)| o == owner && *r == region)
            .filter(|((.., n), t)| t.is_some() && !committed.is_some_and(|c| c.contains_key(n)))
            .count();
        committed.map_or(0, BTreeMap::len) + new
    }

    /// Applies the calls in the order of owner, region and name, so that the threads of the
    /// region copies do not decide the result.
    fn commit(&mut self) {
        for ((owner, _, name), timer) in std::mem::take(&mut self.pending) {
            let Some(timer) = timer else {
                self.remove(&owner, &name);
                continue;
            };
            let held = self.owners.get(&owner);
            let runs = held.and_then(|t| t.get(&name));
            if timer.every.is_some() && runs.is_some_and(|t| t.every == timer.every) {
                continue;
            }
            if runs.is_none() && held.is_some_and(|t| t.len() >= MAX_TIMERS) {
                tracing::warn!(
                    plugin.id = %owner.0,
                    "a timer was dropped: {MAX_TIMERS} are pending"
                );
                continue;
            }
            self.put(owner, name, timer);
        }
    }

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
    fn fire(&mut self) -> Vec<(Owner, String, bool)> {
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
            fired.push((owner, name, every.is_none()));
        }
        fired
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
        let new = books.seen(&owner, by.region, name).is_none();
        if new && books.held(&owner, by.region) >= MAX_TIMERS {
            return Err(format!(
                "a plugin has at most {MAX_TIMERS} timers in a world"
            ));
        }
        let timer = Timer {
            due: books.now + u64::from(ticks),
            every: repeat.then_some(ticks),
        };
        books
            .pending
            .insert((owner, by.region, name.to_owned()), Some(timer));
        Ok(())
    }

    /// Removes a timer of the calling copy; whether there was one.
    ///
    /// # Errors
    ///
    /// When the timers cannot be reached.
    pub(crate) fn unschedule(&self, by: &Sender<'_>, name: &str) -> Result<bool, String> {
        let mut books = self.timers.lock().map_err(|_| lock_err())?;
        let owner = owner(by);
        let found = books.seen(&owner, by.region, name).is_some();
        // A name that is not there needs no record, so that no plugin grows the list.
        if found {
            books
                .pending
                .insert((owner, by.region, name.to_owned()), None);
        }
        Ok(found)
    }

    /// Tells the timers which tick runs, and commits the calls made since the last one.
    pub(crate) fn set_timer_tick(&self, tick: u64) {
        if let Ok(mut books) = self.timers.lock() {
            books.commit();
            books.now = tick;
        }
    }

    /// The timers that are due in this tick, each with whether it ran for the last time.
    pub(crate) fn fire_timers(&self) -> Vec<(Owner, String, bool)> {
        let Ok(mut books) = self.timers.lock() else {
            return Vec::new();
        };
        books.commit();
        books.fire()
    }

    /// Keeps a timer that found no copy, to run in the next tick.
    pub(crate) fn retry_timer(&self, owner: Owner, name: String) {
        if let Ok(mut books) = self.timers.lock() {
            let due = books.now + 1;
            books.put(owner, name, Timer { due, every: None });
        }
    }

    /// Forgets the timers of the owners that `gone` names.
    pub(crate) fn drop_timers(&self, gone: impl Fn(&Owner) -> bool) {
        if let Ok(mut books) = self.timers.lock() {
            books.commit();
            let owners: Vec<Owner> = books.owners.keys().filter(|o| gone(o)).cloned().collect();
            for owner in owners {
                for (name, t) in books.owners.remove(&owner).unwrap_or_default() {
                    books.due.remove(&(t.due, owner.clone(), name));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
