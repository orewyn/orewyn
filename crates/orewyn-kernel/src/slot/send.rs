//! What the kernel asks of a slot: each method sends one message through the plugin's inbox
//! and reads its answer. What only reads how the plugin is does not queue, so that no tick
//! waits behind a handler for it.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::PluginSlot;
use super::deliver::deliver;
use super::lane::Posted;
use super::port::{Ask, Done, PluginAnswer, PluginCall};
use super::seat::Seat;
use crate::kernel::claims::{Lent, Level};
use crate::kernel::handles;
use crate::kernel::plugin::{PluginFault, TrapSignal};
use crate::kernel::reload::{Code, Prepared};

/// Clears the mark of a periodic save when it ends, also by a panic: the next save then
/// posts to the inbox and takes the panic on.
struct Saved(Arc<AtomicBool>);

impl Drop for Saved {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// An answer of the wrong kind, which [`deliver`] never gives.
fn wrong() -> String {
    "the plugin gave no answer to the call".to_owned()
}

impl PluginSlot {
    /// Puts `work` in the inbox. A call with a `limit` to a plugin whose earlier call still
    /// runs is not posted: it is late at once.
    pub(crate) fn post<R: Send + 'static>(
        &self,
        limit: Option<Duration>,
        work: impl FnOnce(&Seat) -> R + Send + 'static,
    ) -> Posted<R> {
        let Some(threads) = &self.threads else {
            // The plugin may ask for what issues a handle, such as a new world.
            return Posted::Ran(handles::sealed(false, || work(&self.seat)));
        };
        if limit.is_some() && self.lane.stalled() {
            return Posted::Late;
        }
        let until = limit.map(|limit| SystemClock.now() + limit);
        let seat = Arc::clone(&self.seat);
        Posted::Waits(self.lane.post(threads, move || work(&seat)), until)
    }

    /// The limit of a call: none for a call that is not in step, or with plugins in step with
    /// the tick (`hard` is `None`).
    pub(crate) fn limit(&self, hard: Option<Duration>, in_step: bool) -> Option<Duration> {
        let hard = hard.filter(|_| in_step)?;
        Some(self.deadline.map_or(hard, |own| own.max(hard)))
    }

    /// Sends a message and waits for its answer, however long it takes.
    fn send(&self, call: PluginCall) -> Option<PluginAnswer> {
        self.post(None, move |seat| deliver(seat.instance().as_mut(), call))
            .wait()
    }

    /// Asks a claimed block's question with the blocks of a world lent to the call, and
    /// takes them back when it ends or its `limit` passes.
    pub(crate) fn claimed(
        &self,
        level: Box<Level>,
        seed: u64,
        ask: Ask,
        limit: Option<Duration>,
    ) -> (Option<Box<Level>>, Result<Done, PluginFault>) {
        let lent = Lent::new(level);
        let call = PluginCall::Claimed {
            level: lent.clone(),
            seed,
            ask,
        };
        let limit = self.limit(limit, call.in_step());
        let posted = self.post(limit, move |seat| deliver(seat.instance().as_mut(), call));
        let done = match posted.wait() {
            Some(PluginAnswer::Claimed { done }) => done,
            None if limit.is_some() => Err(PluginFault::Late),
            _ => Err(PluginFault::Failed(wrong())),
        };
        (lent.take(), done)
    }

    /// The new traps, and why the first one happened; `None` while a call runs.
    pub(crate) fn take_traps(&self) -> Option<(u32, Option<String>)> {
        let mut instance = self.seat.idle()?;
        let n = instance.take_traps();
        let why = (n > 0).then(|| instance.first_trap()).flatten();
        Some((n, why))
    }

    /// Gives the plugin the signal. One whose call runs has it from the time that it was
    /// added.
    pub(crate) fn report_traps(&self, signal: &TrapSignal) {
        if let Some(mut instance) = self.seat.idle() {
            instance.report_traps(signal);
        }
    }

    pub(crate) fn revive(&self) -> bool {
        self.seat.idle().is_some_and(|mut i| i.revive())
    }

    /// The memory that the plugin holds; 0 while a call runs.
    pub(crate) fn memory_bytes(&self) -> u64 {
        self.seat.idle().map_or(0, |mut i| i.memory_bytes())
    }

    /// Stops the plugin, after what is in its inbox.
    pub fn stop(&mut self) {
        let _ = self.post(None, |seat| seat.instance().disabled());
    }

    /// Starts or ends a pause, after what is in the inbox.
    pub(crate) fn set_paused(&self, paused: bool) {
        let _ = self.post(None, move |seat| seat.instance().pause(paused));
    }

    pub(crate) fn save_state(&self) -> Result<Option<Vec<u8>>, PluginFault> {
        match self.send(PluginCall::Save) {
            Some(PluginAnswer::Saved(result)) => result,
            _ => Err(PluginFault::Failed(wrong())),
        }
    }

    /// Saves after what is in the inbox, unless its last save has not ended. The tick waits
    /// for it only with `wait`, when plugins run in step with the tick
    /// ([ADR-3793](../../../../docs/adr/ADR-3793-no-tick-waits-for-a-periodic-save.md)).
    pub(crate) fn periodic_save(&self, wait: bool) {
        if self.saving.swap(true, Ordering::AcqRel) {
            return;
        }
        let saved = Saved(Arc::clone(&self.saving));
        let save = self.post(None, move |seat| {
            let _saved = saved;
            seat.instance().periodic_save();
        });
        if wait {
            let _ = save.wait();
        }
    }

    pub(crate) fn prepare(
        &self,
        code: &Code,
        from: &str,
        state: Vec<u8>,
    ) -> Result<Prepared, String> {
        let call = PluginCall::Prepare {
            code: Code::clone(code),
            from: from.to_owned(),
            state,
        };
        match self.send(call) {
            Some(PluginAnswer::Prepared(result)) => result,
            _ => Err(wrong()),
        }
    }

    /// Migrates the rows of a component, and gives the prepared copy back with them.
    pub(crate) fn migrate(
        &self,
        prepared: Prepared,
        component: &str,
        from: u32,
        rows: u32,
        bytes: Vec<u8>,
    ) -> Result<(Prepared, Vec<u8>), String> {
        let call = PluginCall::Migrate {
            prepared,
            component: component.to_owned(),
            from,
            rows,
            bytes,
        };
        match self.send(call) {
            Some(PluginAnswer::Migrated { prepared, rows }) => Ok((prepared, rows?)),
            _ => Err(wrong()),
        }
    }

    pub(crate) fn commit(&mut self, prepared: Prepared) {
        let committed = self.post(None, move |seat| {
            let mut instance = seat.instance();
            instance.commit(prepared);
            (instance.deadline(), instance.ticks())
        });
        if let Some((deadline, ticks)) = committed.wait() {
            (self.deadline, self.ticks) = (deadline, ticks);
        }
    }

    pub(crate) fn restore_state(&self, from: &str, state: Vec<u8>) -> Result<(), String> {
        let call = PluginCall::Restore {
            from: from.to_owned(),
            state,
        };
        match self.send(call) {
            Some(PluginAnswer::Restored(result)) => result,
            _ => Err(wrong()),
        }
    }
}
