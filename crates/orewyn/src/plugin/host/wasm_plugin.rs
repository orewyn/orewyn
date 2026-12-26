//! The kernel's view of a WebAssembly plugin: a cell, called for each tick,
//! hook and reload.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::kernel::reload::{Code, Prepared, StateEntry};
use crate::kernel::{Hook, PluginFault, PluginInstance, TickInput, TickOutput};
use crate::plugin::contracts::{ContractError, Value};

use crate::plugin::host::cell::{Cell, HOOKS, HOOKS_VERSION, Pending, Routes, section_bytes};
use crate::plugin::host::copy::{Copy, Shared};

/// The kernel's view of a WebAssembly plugin.
pub struct WasmPlugin {
    /// The plugin's cell.
    pub cell: Arc<Mutex<Cell>>,
    /// Traps since the kernel last asked.
    pub traps: Arc<AtomicU32>,
    /// For a world or region copy: the routes it is in, and its key there.
    pub route: Option<(Arc<Routes>, String)>,
    /// Whether the plugin exports the merge and split hooks.
    pub hooks: bool,
}

impl Drop for WasmPlugin {
    fn drop(&mut self) {
        if let Some((routes, world)) = &self.route {
            routes.remove(world);
        }
    }
}

impl PluginInstance for WasmPlugin {
    fn tick(&mut self, input: TickInput) -> Result<TickOutput, PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.tick(input),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn claimed(&mut self) -> Option<&mut dyn crate::kernel::ClaimedBlocks> {
        Some(self)
    }

    fn take_traps(&mut self) -> u32 {
        self.traps.swap(0, Ordering::Relaxed)
    }

    fn memory_bytes(&mut self) -> u64 {
        let Ok(cell) = self.cell.lock() else {
            return 0;
        };
        let held = cell.copy.as_ref().map(|c| c.store.data().limits.held);
        held.map_or(0, |bytes| u64::try_from(bytes).unwrap_or(u64::MAX))
    }

    fn save_state(&mut self) -> Result<Option<Vec<StateEntry>>, PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.save(),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn periodic_save(&mut self) {
        if let Ok(mut c) = self.cell.lock() {
            c.save_periodic();
        }
    }

    fn prepare(
        &mut self,
        code: &Code,
        from: &str,
        entries: Vec<StateEntry>,
    ) -> Result<Prepared, String> {
        let shared = Arc::clone(code)
            .downcast::<Shared>()
            .map_err(|_| "the code is not a WebAssembly package".to_owned())?;
        let context = self
            .cell
            .lock()
            .map_err(|_| "the plugin lock is poisoned".to_owned())?
            .context
            .clone();
        let mut copy =
            Copy::new(&shared, &context).map_err(|e| format!("the new copy did not start: {e}"))?;
        let id = &shared.manifest.id;
        let hooks = has_region_hooks(&mut copy);
        let saved = if entries.is_empty() {
            None
        } else if copy.has_state() {
            copy.restore(from, &entries)
                .map_err(|e| format!("the new copy did not restore its state: {e}"))?;
            Some((from.to_owned(), entries))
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
            hooks,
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
            self.hooks = p.hooks;
        }
    }

    fn restore_state(&mut self, from: &str, entries: Vec<StateEntry>) -> Result<(), String> {
        let mut c = self
            .cell
            .lock()
            .map_err(|_| "the plugin lock is poisoned".to_owned())?;
        let Some(copy) = c.copy.as_mut() else {
            return Err("no live copy".to_owned());
        };
        if entries.is_empty() || !copy.has_state() {
            return Ok(());
        }
        copy.restore(from, &entries)?;
        c.saved = Some((from.to_owned(), entries));
        Ok(())
    }

    fn has_hooks(&self) -> bool {
        self.hooks
    }

    fn hook(&mut self, hook: &Hook<'_>) -> Result<Vec<u8>, PluginFault> {
        let (name, args): (&str, Vec<Value>) = match hook {
            Hook::MergeOut => ("merge-out", Vec::new()),
            Hook::MergeIn { from, state } => (
                "merge-in",
                vec![Value::U64(from.0), Value::Bytes((*state).to_vec())],
            ),
            Hook::SplitOut { into, sections } => (
                "split-out",
                vec![Value::U64(into.0), Value::Bytes(section_bytes(sections))],
            ),
            Hook::SplitIn { from, state } => (
                "split-in",
                vec![Value::U64(from.0), Value::Bytes((*state).to_vec())],
            ),
        };
        let result = match self.cell.lock() {
            Ok(mut c) => c.contract(HOOKS, HOOKS_VERSION, name, &args),
            Err(_) => return Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        };
        match result {
            Ok(Value::Bytes(b)) => Ok(b),
            Ok(_) => Ok(Vec::new()),
            Err(ContractError::Trapped(why)) => Err(PluginFault::Trap(why)),
            Err(e) => Err(PluginFault::Failed(e.to_string())),
        }
    }

    fn disabled(&mut self) {
        if let Ok(c) = self.cell.lock() {
            c.spares.close();
        }
        if let Some((routes, world)) = &self.route {
            routes.remove(world);
        }
    }
}

/// Whether the copy exports the merge and split hooks.
fn has_region_hooks(copy: &mut Copy) -> bool {
    copy.exports(HOOKS, HOOKS_VERSION)
}

impl crate::kernel::ClaimedBlocks for WasmPlugin {
    fn block_hook(
        &mut self,
        level: &mut Option<Box<crate::kernel::Level>>,
        hook: crate::plugin::BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.block_hook(level, hook, seed, starts),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn block_use(
        &mut self,
        level: &mut Option<Box<crate::kernel::Level>>,
        seed: u64,
        at: u64,
        player: crate::plugin::contracts::Handle,
        face: u8,
        item: &str,
    ) -> Result<bool, PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.block_use(level, seed, at, player, face, item),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn station(
        &mut self,
        level: &mut Option<Box<crate::kernel::Level>>,
        seed: u64,
        at: u64,
        question: &crate::kernel::Question,
    ) -> Result<crate::kernel::Answer, PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.station(level, seed, at, question),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }
}
