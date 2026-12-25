//! A WebAssembly plugin as the provider of a contract.

use std::sync::{Arc, Mutex, TryLockError};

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
