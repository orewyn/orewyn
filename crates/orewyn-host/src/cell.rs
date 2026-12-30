//! A plugin ID's copy, renewed after a trap, behind a lock that both the
//! kernel (ticks) and callers of its contracts (provider calls) use.

use crate::plugin::logs::{self, Quote};
use std::sync::Arc;

use crate::kernel::{PluginFault, TickInput, TickOutput, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::traps::Traps;

use crate::plugin::host::backoff::Backoff;
use crate::plugin::host::copy::{Copy, Shared};
use crate::plugin::host::spares::Spares;

/// The copy of one plugin and its trap count.
pub struct Cell {
    pub(crate) shared: Arc<Shared>,
    pub(crate) copy: Option<Copy>,
    /// Outside the lock, so the kernel can read it while a provider call runs.
    traps: Arc<Traps>,
    /// The last good save: the version that saved, and the state.
    pub(crate) saved: Option<(String, Vec<u8>)>,
    /// Spare copies for the calls that make chunks.
    pub(crate) spares: Arc<Spares>,
    /// Holds back the next try when a new copy did not start.
    retry: Backoff,
    /// A copy started late, so the kernel has still to send it everything.
    revived: bool,
    /// The number of the last call into the plugin. It outlives a copy.
    calls: u64,
}

/// A new copy that waits for the swap of a reload.
pub(crate) struct Pending {
    pub(crate) shared: Arc<Shared>,
    pub(crate) copy: Copy,
    pub(crate) saved: Option<(String, Vec<u8>)>,
}

impl Cell {
    /// Starts the first copy.
    ///
    /// # Errors
    ///
    /// Why the plugin did not load.
    /// `born` is what `start` reads for a plugin that is not on yet.
    pub(crate) fn new(
        shared: Arc<Shared>,
        traps: Arc<Traps>,
        born: Option<&Arc<Worlds>>,
    ) -> Result<Self, String> {
        let mut copy = Copy::born(&shared, born)?;
        let spares = Arc::new(Spares::new(Arc::clone(&traps)));
        spares.follow(&mut copy);
        Ok(Self {
            shared,
            copy: Some(copy),
            traps,
            saved: None,
            spares,
            retry: Backoff::default(),
            revived: false,
            calls: 0,
        })
    }

    /// After a trap the old memory is gone: start a fresh copy and run `init`,
    /// then restore the last good save
    /// ([ADR-0062](../../docs/adr/ADR-0062-periodic-saves-for-trap-recovery.md)).
    pub(crate) fn renew(&mut self, why: &str) {
        self.traps.add(why);
        let id = &self.shared.manifest.id;
        if let Some(why) = logs::quote(id, Quote::Fault, why) {
            tracing::warn!(
                plugin.id = %id,
                exception.message = %why,
                "the plugin trapped; starting a new copy"
            );
        }
        self.copy = None;
        self.retry.succeeded();
        self.start_again();
    }

    /// Starts a copy where there is none, unless the last try was too short ago.
    fn start_again(&mut self) -> bool {
        if self.copy.is_some() || !self.retry.due(&*self.shared.time) {
            return false;
        }
        self.copy = self.fresh_copy();
        match self.copy {
            Some(_) => self.retry.succeeded(),
            None => self.retry.failed(&*self.shared.time),
        }
        self.copy.is_some()
    }

    /// The live copy, started again if need be.
    pub(super) fn live(&mut self) -> Option<&mut Copy> {
        if self.start_again() {
            self.revived = true;
        }
        self.copy.as_mut()
    }

    /// Gives the next call its number: what a host function queues in `copy` carries it.
    pub(super) fn number(&mut self, copy: &mut Copy) {
        self.calls += 1;
        copy.store.data_mut().caller.call = self.calls;
    }

    /// The live copy for a new call, which gets the next number.
    pub(super) fn called(&mut self) -> Option<&mut Copy> {
        self.calls += 1;
        let call = self.calls;
        let copy = self.live()?;
        copy.store.data_mut().caller.call = call;
        Some(copy)
    }

    /// Whether a copy started late since the last call, after trying to start one.
    pub(crate) fn take_revived(&mut self) -> bool {
        self.live();
        // A copy that is still down is asked again in the next tick.
        if self.copy.is_none() {
            self.traps.tell();
        }
        std::mem::take(&mut self.revived)
    }

    fn start_copy(&self) -> Option<Copy> {
        Copy::new(&self.shared)
            .inspect_err(|e| {
                tracing::error!(
                    plugin.id = %self.shared.manifest.id,
                    exception.message = %logs::cut(e),
                    "a new copy did not start"
                );
            })
            .ok()
    }

    /// A new copy with the last save restored. A restore that fails counts as
    /// one more trap and the copy starts empty.
    fn fresh_copy(&mut self) -> Option<Copy> {
        let mut copy = self.start_copy()?;
        let saved = self.saved.as_ref().filter(|s| !s.1.is_empty());
        let Some((from, state)) = saved.filter(|_| copy.has_state()) else {
            return Some(copy);
        };
        let id = &self.shared.manifest.id;
        match copy.restore(from, state) {
            Ok(()) => {
                tracing::info!(plugin.id = %id, "the new copy restored the last save");
                Some(copy)
            }
            Err(e) => {
                self.traps.add(&e);
                if let Some(why) = logs::quote(id, Quote::Fault, e) {
                    tracing::warn!(
                        plugin.id = %id,
                        exception.message = %why,
                        "the restore after a trap failed; the copy starts empty"
                    );
                }
                self.start_copy()
            }
        }
    }

    /// Calls the save hook of the live copy. `None`: the plugin has none.
    pub(crate) fn save(&mut self) -> Result<Option<Vec<u8>>, PluginFault> {
        let Some(copy) = self.called() else {
            return Err(PluginFault::Trap("no live copy".to_owned()));
        };
        if !copy.has_state() {
            return Ok(None);
        }
        let r = copy.save();
        if let Err(PluginFault::Trap(why)) = &r {
            let why = why.clone();
            self.renew(&why);
        }
        r.map(Some)
    }

    pub(crate) fn save_periodic(&mut self) {
        let version = self.shared.manifest.version.to_string();
        match self.save() {
            Ok(Some(state)) => self.saved = Some((version, state)),
            Ok(None) => {}
            Err(e) => {
                let id = &self.shared.manifest.id;
                if let Some(why) = logs::quote(id, Quote::Fault, e) {
                    tracing::warn!(
                        plugin.id = %id,
                        exception.message = %why,
                        "the periodic save failed; the previous save stays"
                    );
                }
            }
        }
    }

    pub(crate) fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        let Some(copy) = self.called() else {
            return Err(PluginFault::Trap("no live copy".to_owned()));
        };
        let r = copy.tick(input);
        if let Err(PluginFault::Trap(why)) = &r {
            let why = why.clone();
            self.renew(&why);
        }
        r
    }

    pub(crate) fn contract(
        &mut self,
        c: &str,
        v: &str,
        f: &str,
        args: &[Value],
    ) -> Result<Value, ContractError> {
        if self.traps.paused() {
            return Err(ContractError::Unavailable(c.to_owned()));
        }
        let Some(copy) = self.called() else {
            return Err(ContractError::Trapped("no live copy".to_owned()));
        };
        let r = copy.contract(c, v, f, args);
        if let Err(ContractError::Trapped(why)) = &r {
            let why = why.clone();
            self.renew(&why);
        }
        r
    }
}
