//! What the kernel asks of a slot: each method sends one message and reads its answer.

use super::PluginSlot;
use super::deliver::deliver;
use super::port::{Ask, Done, PluginAnswer, PluginCall};
use crate::kernel::claims::Level;
use crate::kernel::plugin::{PluginFault, TickOutput, TrapSignal};
use crate::kernel::reload::{Code, Prepared};

/// An answer of the wrong kind, which [`deliver`] never gives.
fn wrong() -> String {
    "the plugin gave no answer to the call".to_owned()
}

impl PluginSlot {
    fn send(&mut self, call: PluginCall) -> PluginAnswer {
        deliver(self.instance.as_mut(), call)
    }

    /// Sends a call that runs the plugin with `input`.
    pub(crate) fn call(&mut self, call: PluginCall) -> Result<TickOutput, PluginFault> {
        match self.send(call) {
            PluginAnswer::Tick(result) => result,
            _ => Err(PluginFault::Failed(wrong())),
        }
    }

    /// Asks a claimed block's question; the blocks in `level` go with the call and come back.
    pub(crate) fn claimed(
        &mut self,
        level: &mut Option<Box<Level>>,
        seed: u64,
        ask: Ask,
    ) -> Result<Done, PluginFault> {
        let call = PluginCall::Claimed {
            level: level.take(),
            seed,
            ask,
        };
        match self.send(call) {
            PluginAnswer::Claimed { level: back, done } => {
                *level = back;
                done
            }
            _ => Err(PluginFault::Failed(wrong())),
        }
    }

    pub(crate) fn ticks(&mut self) -> bool {
        matches!(self.send(PluginCall::Ticks), PluginAnswer::Ticks(true))
    }

    pub(crate) fn take_traps(&mut self) -> (u32, Option<String>) {
        match self.send(PluginCall::TakeTraps) {
            PluginAnswer::Traps(n, why) => (n, why),
            _ => (0, None),
        }
    }

    pub(crate) fn report_traps(&mut self, signal: &TrapSignal) {
        self.send(PluginCall::ReportTraps(TrapSignal::clone(signal)));
    }

    pub(crate) fn revive(&mut self) -> bool {
        matches!(self.send(PluginCall::Revive), PluginAnswer::Revived(true))
    }

    pub(crate) fn memory_bytes(&mut self) -> u64 {
        match self.send(PluginCall::Memory) {
            PluginAnswer::Memory(bytes) => bytes,
            _ => 0,
        }
    }

    /// Stops the plugin.
    pub fn stop(&mut self) {
        self.send(PluginCall::Stop);
    }

    pub(crate) fn set_paused(&mut self, paused: bool) {
        self.send(PluginCall::Pause(paused));
    }

    pub(crate) fn save_state(&mut self) -> Result<Option<Vec<u8>>, PluginFault> {
        match self.send(PluginCall::Save) {
            PluginAnswer::Saved(result) => result,
            _ => Err(PluginFault::Failed(wrong())),
        }
    }

    pub(crate) fn periodic_save(&mut self) {
        self.send(PluginCall::PeriodicSave);
    }

    pub(crate) fn prepare(
        &mut self,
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
            PluginAnswer::Prepared(result) => result,
            _ => Err(wrong()),
        }
    }

    /// Migrates the rows of a component, and gives the prepared copy back with them.
    pub(crate) fn migrate(
        &mut self,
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
            PluginAnswer::Migrated { prepared, rows } => Ok((prepared, rows?)),
            _ => Err(wrong()),
        }
    }

    pub(crate) fn commit(&mut self, prepared: Prepared) {
        self.send(PluginCall::Commit(prepared));
    }

    pub(crate) fn restore_state(&mut self, from: &str, state: Vec<u8>) -> Result<(), String> {
        let call = PluginCall::Restore {
            from: from.to_owned(),
            state,
        };
        match self.send(call) {
            PluginAnswer::Restored(result) => result,
            _ => Err(wrong()),
        }
    }
}
