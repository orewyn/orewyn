//! The kernel's view of a WebAssembly plugin: a cell, called for each tick,
//! hook and reload.

use orewyn_shared::world::behaviour::Held;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard};

use crate::kernel::TrapSignal;
use crate::kernel::reload::{Code, Prepared};
use crate::kernel::{PluginFault, PluginInstance, TickInput, TickOutput};
use crate::plugin::host::traps::Traps;

use crate::plugin::host::cell::{Cell, Pending};
use crate::plugin::host::copy::{Copy, Shared};

/// The kernel's view of a WebAssembly plugin.
pub struct WasmPlugin {
    /// The plugin's cell.
    pub cell: Arc<Mutex<Cell>>,
    /// Traps since the kernel last asked.
    pub traps: Arc<Traps>,
}

impl WasmPlugin {
    /// The cell, or a trap when its lock is poisoned.
    fn locked(&self) -> Result<MutexGuard<'_, Cell>, PluginFault> {
        self.cell
            .lock()
            .map_err(|_| PluginFault::Trap("the plugin lock is poisoned".to_owned()))
    }
}

impl PluginInstance for WasmPlugin {
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        self.locked()?.tick(input)
    }

    fn deadline(&self) -> Option<std::time::Duration> {
        self.cell.lock().ok().map(|c| c.shared.limits.hard_deadline)
    }

    fn ticks(&self) -> bool {
        self.cell
            .lock()
            .is_ok_and(|c| c.shared.ticks.load(Ordering::Relaxed))
    }

    fn claimed(&mut self) -> Option<&mut dyn crate::kernel::ClaimedBlocks> {
        Some(self)
    }

    fn take_traps(&mut self) -> u32 {
        self.traps.take()
    }

    fn first_trap(&self) -> Option<String> {
        self.traps.first().map(str::to_owned)
    }

    fn report_traps(&mut self, signal: &TrapSignal) {
        self.traps.report_to(signal);
    }

    fn revive(&mut self) -> bool {
        // A copy that a call holds is alive.
        self.cell.try_lock().is_ok_and(|mut c| c.take_revived())
    }

    fn memory_bytes(&mut self) -> u64 {
        // A call of a contract may hold the cell.
        let Ok(cell) = self.cell.try_lock() else {
            return 0;
        };
        let held = cell.copy.as_ref().map(|c| c.store.data().limits.held);
        held.map_or(0, |bytes| u64::try_from(bytes).unwrap_or(u64::MAX))
    }

    fn save_state(&mut self) -> Result<Option<Vec<u8>>, PluginFault> {
        self.locked()?.save()
    }

    fn periodic_save(&mut self) {
        if let Ok(mut c) = self.cell.lock() {
            c.save_periodic();
        }
    }

    fn prepare(&mut self, code: &Code, from: &str, state: Vec<u8>) -> Result<Prepared, String> {
        let shared = Arc::clone(code)
            .downcast::<Shared>()
            .map_err(|_| "the code is not a WebAssembly package".to_owned())?;
        let mut copy =
            Copy::new(&shared).map_err(|e| format!("the new copy did not start: {e}"))?;
        let id = &shared.manifest.id;
        if let Ok(mut c) = self.cell.lock() {
            c.number(&mut copy);
        }
        let saved = if state.is_empty() {
            None
        } else if copy.has_state() {
            copy.restore(from, &state)
                .map_err(|e| format!("the new copy did not restore its state: {e}"))?;
            Some((from.to_owned(), state))
        } else {
            tracing::warn!(
                plugin.id = %id,
                "the new version exports no state hooks; its memory state is lost"
            );
            None
        };
        Ok(Box::new(Pending {
            shared,
            copy,
            saved,
        }))
    }

    fn migrate(
        &mut self,
        prepared: &mut Prepared,
        component: &str,
        from: u32,
        rows: u32,
        bytes: &[u8],
    ) -> Result<Vec<u8>, String> {
        let p = prepared
            .downcast_mut::<Pending>()
            .ok_or_else(|| "the prepared copy is not a WebAssembly copy".to_owned())?;
        if let Ok(mut c) = self.cell.lock() {
            c.number(&mut p.copy);
        }
        p.copy.migrate(component, from, rows, bytes)
    }

    fn commit(&mut self, prepared: Prepared) {
        let Ok(p) = prepared.downcast::<Pending>() else {
            return;
        };
        let p = *p;
        if let Ok(mut c) = self.cell.lock() {
            c.shared = p.shared;
            let mut copy = p.copy;
            c.spares.follow(&mut copy);
            c.copy = Some(copy);
            c.saved = p.saved;
        }
    }

    fn restore_state(&mut self, from: &str, state: Vec<u8>) -> Result<(), String> {
        let mut c = self
            .cell
            .lock()
            .map_err(|_| "the plugin lock is poisoned".to_owned())?;
        let Some(copy) = c.called() else {
            return Err("no live copy".to_owned());
        };
        if state.is_empty() || !copy.has_state() {
            return Ok(());
        }
        copy.restore(from, &state)?;
        c.saved = Some((from.to_owned(), state));
        Ok(())
    }

    fn pause(&mut self, paused: bool) {
        self.traps.set_paused(paused);
    }

    fn disabled(&mut self) {
        if let Ok(c) = self.cell.lock() {
            c.spares.close();
        }
    }
}

impl crate::kernel::ClaimedBlocks for WasmPlugin {
    fn block_hook(
        &mut self,
        level: &crate::kernel::Lent,
        hook: crate::plugin::BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        self.locked()?.block_hook(level, hook, seed, starts)
    }

    fn bone_meal(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
    ) -> Result<bool, PluginFault> {
        self.locked()?.bone_meal(level, seed, at)
    }

    fn block_steps(
        &mut self,
        level: &crate::kernel::Lent,
        hook: crate::plugin::BlockHook,
        seed: u64,
        steps: &[crate::kernel::Footstep],
    ) -> Result<(), PluginFault> {
        self.locked()?.block_steps(level, hook, seed, steps)
    }

    fn block_use(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        player: crate::plugin::contracts::Handle,
        hand: (u8, bool),
        item: &str,
    ) -> Result<bool, PluginFault> {
        self.locked()?
            .block_use(level, seed, at, player, hand, item)
    }

    fn block_dispense(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.locked()?.block_dispense(level, seed, at, facing, item)
    }

    fn hold_use(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        used: &crate::kernel::HeldCall,
    ) -> Result<u32, PluginFault> {
        self.locked()?.hold_use(level, seed, used)
    }

    fn held_steps(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        uses: &[crate::kernel::HeldCall],
    ) -> Result<Vec<u32>, PluginFault> {
        self.locked()?.held_steps(level, seed, uses)
    }

    fn held_ends(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        uses: &[crate::kernel::HeldCall],
    ) -> Result<(), PluginFault> {
        self.locked()?.held_ends(level, seed, uses)
    }

    fn station(
        &mut self,
        level: &crate::kernel::Lent,
        seed: u64,
        at: u64,
        question: &crate::kernel::Question,
    ) -> Result<crate::kernel::Answer, PluginFault> {
        self.locked()?.station(level, seed, at, question)
    }
}
