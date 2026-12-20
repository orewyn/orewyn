//! A plugin ID's copy, renewed after a trap, behind a lock that both the
//! kernel (ticks) and callers of its contracts (provider calls) use.

use std::sync::{Arc, Mutex, TryLockError};

use loam_contracts::{ContractError, DynContract, Value};
use loam_kernel::{PluginFault, PluginInstance, TickInput, TickOutput};

use crate::copy::{Copy, Shared};

/// The copy of one plugin and its trap count.
pub struct Cell {
    shared: Arc<Shared>,
    copy: Option<Copy>,
    traps: u32,
}

impl Cell {
    /// Starts the first copy.
    ///
    /// # Errors
    ///
    /// Why the plugin did not load.
    pub fn new(shared: Arc<Shared>) -> Result<Self, String> {
        let copy = Copy::new(&shared)?;
        Ok(Self {
            shared,
            copy: Some(copy),
            traps: 0,
        })
    }

    /// After a trap the old memory is gone: start a fresh copy and run `init`.
    fn renew(&mut self, why: &str) {
        self.traps += 1;
        let id = &self.shared.manifest.id;
        tracing::warn!(plugin = %id, "the plugin trapped: {why}; starting a new copy");
        self.copy = match Copy::new(&self.shared) {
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

    fn contract(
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

/// The kernel's view of a WebAssembly plugin.
pub struct WasmPlugin(pub Arc<Mutex<Cell>>);

impl PluginInstance for WasmPlugin {
    fn tick(&mut self, input: &TickInput) -> Result<TickOutput, PluginFault> {
        match self.0.lock() {
            Ok(mut c) => c.tick(input),
            Err(_) => Err(PluginFault::Trap("the plugin lock is poisoned".to_owned())),
        }
    }

    fn take_traps(&mut self) -> u32 {
        self.0
            .lock()
            .map_or(0, |mut c| std::mem::take(&mut c.traps))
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
