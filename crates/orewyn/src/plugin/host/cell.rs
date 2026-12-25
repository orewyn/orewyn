//! A plugin ID's copy, renewed after a trap, behind a lock that both the
//! kernel (ticks) and callers of its contracts (provider calls) use.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock, TryLockError};

use crate::kernel::reload::StateEntry;
use crate::kernel::{PluginFault, ScopeContext, TickInput, TickOutput};
use crate::plugin::contracts::{ContractError, DynContract, Value};

use crate::plugin::host::copy::{Copy, Shared};
use crate::plugin::host::spares::Spares;

/// The copy of one plugin and its trap count.
pub struct Cell {
    pub(crate) shared: Arc<Shared>,
    pub(crate) context: ScopeContext,
    pub(crate) copy: Option<Copy>,
    /// Outside the lock, so the kernel can read it while a provider call runs.
    traps: Arc<AtomicU32>,
    /// The last good save: the version that saved, and the entries.
    pub(crate) saved: Option<(String, Vec<StateEntry>)>,
    /// Spare copies for the calls that make chunks.
    pub(crate) spares: Arc<Spares>,
}

/// A new copy that waits for the swap of a reload.
pub(crate) struct Pending {
    pub(crate) shared: Arc<Shared>,
    pub(crate) copy: Copy,
    pub(crate) saved: Option<(String, Vec<StateEntry>)>,
    pub(crate) hooks: bool,
}

impl Cell {
    /// Starts the first copy.
    ///
    /// # Errors
    ///
    /// Why the plugin did not load.
    pub fn new(
        shared: Arc<Shared>,
        traps: Arc<AtomicU32>,
        context: ScopeContext,
    ) -> Result<Self, String> {
        let mut copy = Copy::new(&shared, &context)?;
        let spares = Arc::new(Spares::new(context.clone(), Arc::clone(&traps)));
        spares.follow(&mut copy);
        Ok(Self {
            shared,
            context,
            copy: Some(copy),
            traps,
            saved: None,
            spares,
        })
    }

    /// Takes the place of this cell with the code of a reload. The spares stay the same
    /// object, so a provider that a world already holds does not answer from the old code.
    pub(crate) fn replace(&mut self, mut next: Self) {
        next.spares = Arc::clone(&self.spares);
        match next.copy.as_mut() {
            Some(copy) => next.spares.follow(copy),
            None => next.spares.close(),
        }
        *self = next;
    }

    /// After a trap the old memory is gone: start a fresh copy and run `init`,
    /// then restore the last good save
    /// ([ADR 0079](../../docs/adr/0079-periodic-saves-for-trap-recovery.md)).
    pub(crate) fn renew(&mut self, why: &str) {
        self.traps.fetch_add(1, Ordering::Relaxed);
        tracing::warn!(
            plugin.id = %self.shared.manifest.id,
            exception.message = %why,
            "the plugin trapped; starting a new copy"
        );
        self.copy = self.fresh_copy();
    }

    fn start_copy(&self) -> Option<Copy> {
        Copy::new(&self.shared, &self.context)
            .inspect_err(|e| {
                tracing::error!(
                    plugin.id = %self.shared.manifest.id,
                    exception.message = %e,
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
        let Some((from, entries)) = saved.filter(|_| copy.has_state()) else {
            return Some(copy);
        };
        let id = &self.shared.manifest.id;
        match copy.restore(from, entries) {
            Ok(()) => {
                tracing::info!(plugin.id = %id, "the new copy restored the last save");
                Some(copy)
            }
            Err(e) => {
                self.traps.fetch_add(1, Ordering::Relaxed);
                tracing::warn!(
                    plugin.id = %id,
                    exception.message = %e,
                    "the restore after a trap failed; the copy starts empty"
                );
                self.start_copy()
            }
        }
    }

    /// Calls the save hook of the live copy. `None`: the plugin has none.
    pub(crate) fn save(&mut self) -> Result<Option<Vec<StateEntry>>, PluginFault> {
        let Some(copy) = self.copy.as_mut() else {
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
            Ok(Some(entries)) => self.saved = Some((version, entries)),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(
                    plugin.id = %self.shared.manifest.id,
                    exception.message = %e,
                    "the periodic save failed; the previous save stays"
                );
            }
        }
    }

    pub(crate) fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
        let Some(copy) = self.copy.as_mut() else {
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
        let Some(copy) = self.copy.as_mut() else {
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

/// The cells of the copies of a world-scope plugin, by world ID, so a
/// contract call can reach the copy of its world.
#[derive(Default)]
pub struct Routes(pub RwLock<BTreeMap<String, Arc<Mutex<Cell>>>>);

impl Routes {
    /// The cell of a world's copy.
    pub fn get(&self, world: &str) -> Option<Arc<Mutex<Cell>>> {
        self.0.read().ok()?.get(world).cloned()
    }

    pub(crate) fn remove(&self, world: &str) {
        if let Ok(mut m) = self.0.write() {
            m.remove(world);
        }
    }
}

/// A WebAssembly plugin as the provider of one contract.
pub struct WasmProvider {
    /// The plugin's cell.
    pub cell: Arc<Mutex<Cell>>,
    /// The spares of the cell, outside its lock.
    pub(crate) spares: Arc<Spares>,
    /// The contract ID.
    pub contract: String,
    /// The contract version.
    pub version: String,
}

impl DynContract for WasmProvider {
    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        // First, so that a chunk that is being made does not hold the copy that ticks call.
        let (contract, version) = (&self.contract, &self.version);
        if let Some(answer) = self.spares.call(contract, version, function, &args) {
            return answer;
        }
        match self.cell.try_lock() {
            Ok(mut c) => c.contract(contract, version, function, &args),
            Err(TryLockError::WouldBlock) => Err(ContractError::Busy(contract.clone())),
            Err(TryLockError::Poisoned(_)) => Err(ContractError::Trapped("poisoned".to_owned())),
        }
    }

    fn call_waiting(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        match self.cell.lock() {
            Ok(mut c) => c.contract(&self.contract, &self.version, function, &args),
            Err(_) => Err(ContractError::Trapped("poisoned".to_owned())),
        }
    }
}

/// The interface of the hooks, and its version.
pub const HOOKS: &str = "host:scope/region-hooks";
/// The version of the hooks interface.
pub const HOOKS_VERSION: &str = "0.1.0";

/// The sections as a hook gets them: x then z, little-endian s32, 8 bytes each.
pub(crate) fn section_bytes(sections: &[crate::model::Section]) -> Vec<u8> {
    sections
        .iter()
        .flat_map(|s| {
            let mut b = [0u8; 8];
            b[..4].copy_from_slice(&s.x.to_le_bytes());
            b[4..].copy_from_slice(&s.z.to_le_bytes());
            b
        })
        .collect()
}
