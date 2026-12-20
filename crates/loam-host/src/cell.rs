//! A plugin ID's copy, renewed after a trap, behind a lock that both the
//! kernel (ticks) and callers of its contracts (provider calls) use.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock, TryLockError};

use loam_contracts::{ContractError, DynContract, Value};
use loam_kernel::{Hook, PluginFault, PluginInstance, ScopeContext, TickInput, TickOutput};

use crate::copy::{Copy, Shared};

/// The copy of one plugin and its trap count.
pub struct Cell {
    shared: Arc<Shared>,
    context: ScopeContext,
    copy: Option<Copy>,
    /// Outside the lock, so the kernel can read it while a provider call runs.
    traps: Arc<AtomicU32>,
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
        let copy = Copy::new(&shared, &context)?;
        Ok(Self {
            shared,
            context,
            copy: Some(copy),
            traps,
        })
    }

    /// After a trap the old memory is gone: start a fresh copy and run `init`.
    fn renew(&mut self, why: &str) {
        self.traps.fetch_add(1, Ordering::Relaxed);
        let id = &self.shared.manifest.id;
        tracing::warn!(plugin = %id, "the plugin trapped: {why}; starting a new copy");
        self.copy = match Copy::new(&self.shared, &self.context) {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::error!(plugin = %id, "a new copy did not start: {e}");
                None
            }
        };
    }

    fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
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

    fn remove(&self, world: &str) {
        if let Ok(mut m) = self.0.write() {
            m.remove(world);
        }
    }
}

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
    fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
        match self.cell.lock() {
            Ok(mut c) => c.tick(input),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn take_traps(&mut self) -> u32 {
        self.traps.swap(0, Ordering::Relaxed)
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
        if let Some((routes, world)) = &self.route {
            routes.remove(world);
        }
    }
}

/// A WebAssembly plugin as the provider of one contract.
pub struct WasmProvider {
    /// The plugin's cell.
    pub cell: Arc<Mutex<Cell>>,
    /// The contract ID.
    pub contract: String,
    /// The contract version.
    pub version: String,
}

impl DynContract for WasmProvider {
    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        match self.cell.try_lock() {
            Ok(mut c) => c.contract(&self.contract, &self.version, function, &args),
            Err(TryLockError::WouldBlock) => Err(ContractError::Busy(self.contract.clone())),
            Err(TryLockError::Poisoned(_)) => Err(ContractError::Trapped("poisoned".to_owned())),
        }
    }
}

/// The interface of the hooks, and its version.
pub const HOOKS: &str = "host:scope/region-hooks";
/// The version of the hooks interface.
pub const HOOKS_VERSION: &str = "0.1.0";

/// The sections as a hook gets them: x then z, little-endian s32, 8 bytes each.
fn section_bytes(sections: &[loam_model::Section]) -> Vec<u8> {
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
