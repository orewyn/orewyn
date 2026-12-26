//! A WebAssembly plugin as the provider of a contract.

use std::sync::{Arc, Mutex, TryLockError};

use crate::kernel::Worlds;
use crate::plugin::WorldSelect;
use crate::plugin::contracts::generated::orewyn_mobs_api as mobs_api;
use crate::plugin::contracts::generated::orewyn_world_gen_api as world_gen_api;
use crate::plugin::contracts::{ContractError, DynContract, Value};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::spares::Spares;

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
    /// The worlds where the plugin is enabled.
    pub(crate) select: WorldSelect,
    /// The worlds, to find the world of a handle.
    pub(crate) worlds: Arc<Worlds>,
}

impl WasmProvider {
    /// A call for a world where the plugin is not enabled is refused. The config picks the
    /// generator of a world, so the `worlds` list does not restrict it.
    fn check_world(&self, args: &[Value]) -> Result<(), ContractError> {
        if [world_gen_api::INFO.id, mobs_api::INFO.id].contains(&self.contract.as_str()) {
            return Ok(());
        }
        let world = args.iter().find_map(|a| match a {
            Value::Handle(h) => self.worlds.world_of(*h),
            _ => None,
        });
        match world {
            Some(w) if !self.select.selects(&w) => Err(ContractError::UnavailableInWorld),
            _ => Ok(()),
        }
    }
}

impl DynContract for WasmProvider {
    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        self.check_world(&args)?;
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
        self.check_world(&args)?;
        match self.cell.lock() {
            Ok(mut c) => c.contract(&self.contract, &self.version, function, &args),
            Err(_) => Err(ContractError::Trapped("poisoned".to_owned())),
        }
    }
}
