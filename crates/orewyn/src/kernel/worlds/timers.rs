//! The timers of `host:schedule`: what each plugin runs later
//! ([ADR-0354](../../../../../docs/adr/ADR-0354-plugin-timers.md)).

use std::collections::{BTreeMap, BTreeSet};

use super::{Sender, Worlds, lock_err};

/// Most timers of one plugin.
const MAX_TIMERS: usize = 1024;
/// The longest name, in bytes.
const MAX_NAME: usize = 256;

/// Who owns a timer: a plugin ID.
pub(crate) type Owner = String;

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
    /// The last call since the last commit for each owner and name: the timer to set, or
    /// `None` to cancel.
    pending: BTreeMap<(Owner, String), Option<Timer>>,
}

impl TimerBooks {
    /// The timer as its plugin sees it: its own calls of this tick, then what was
    /// committed.
    fn seen(&self, owner: &str, name: &str) -> Option<Timer> {
        match self.pending.get(&(owner.to_owned(), name.to_owned())) {
            Some(timer) => *timer,
            None => self.owners.get(owner).and_then(|t| t.get(name)).copied(),
        }
    }

    /// The timers that the owner has, with those that it has set since.
    fn held(&self, owner: &str) -> usize {
        let committed = self.owners.get(owner);
        let new = self
            .pending
            .range((owner.to_owned(), String::new())..)
            .take_while(|((o, _), _)| o == owner)
            .filter(|((_, n), t)| t.is_some() && !committed.is_some_and(|c| c.contains_key(n)))
            .count();
        committed.map_or(0, BTreeMap::len) + new
    }

    /// Applies the calls in the order of owner and name, so that the threads of the plugins
    /// do not decide the result.
    fn commit(&mut self) {
        for ((owner, name), timer) in std::mem::take(&mut self.pending) {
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
                    plugin.id = %owner,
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

    fn remove(&mut self, owner: &str, name: &str) -> bool {
        let Some(timers) = self.owners.get_mut(owner) else {
            return false;
        };
        let Some(old) = timers.remove(name) else {
            return false;
        };
        if timers.is_empty() {
            self.owners.remove(owner);
        }
        self.due
            .remove(&(old.due, owner.to_owned(), name.to_owned()));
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

impl Worlds {
    /// Sets a timer of the calling plugin, in place of one of the same name. A repeat that
    /// already runs at this period keeps its ticks, so that the `start` of a reloaded
    /// plugin does not put it off.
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
        let new = books.seen(by.plugin, name).is_none();
        if new && books.held(by.plugin) >= MAX_TIMERS {
            return Err(format!("a plugin has at most {MAX_TIMERS} timers"));
        }
        let timer = Timer {
            due: books.now + u64::from(ticks),
            every: repeat.then_some(ticks),
        };
        books
            .pending
            .insert((by.plugin.to_owned(), name.to_owned()), Some(timer));
        Ok(())
    }

    /// Removes a timer of the calling plugin; whether there was one.
    ///
    /// # Errors
    ///
    /// When the timers cannot be reached.
    pub(crate) fn unschedule(&self, by: &Sender<'_>, name: &str) -> Result<bool, String> {
        let mut books = self.timers.lock().map_err(|_| lock_err())?;
        let found = books.seen(by.plugin, name).is_some();
        // A name that is not there needs no record, so that no plugin grows the list.
        if found {
            books
                .pending
                .insert((by.plugin.to_owned(), name.to_owned()), None);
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

    /// Keeps a timer of a plugin that is off, to run in the next tick.
    pub(crate) fn retry_timer(&self, owner: Owner, name: String) {
        if let Ok(mut books) = self.timers.lock() {
            let due = books.now + 1;
            books.put(owner, name, Timer { due, every: None });
        }
    }

    /// Forgets the timers of the owners that `gone` names.
    pub(crate) fn drop_timers(&self, gone: impl Fn(&str) -> bool) {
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
