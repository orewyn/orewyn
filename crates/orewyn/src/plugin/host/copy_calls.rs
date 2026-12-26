//! Calls of the contracts that a plugin provides.

use wasmtime::component::{Func, Val};

use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::copy::Copy;
use crate::plugin::host::deadline::arm;
use crate::plugin::host::typed;
use crate::plugin::host::val::{from_result_val, to_val};

/// A function that a copy exports, resolved once.
#[derive(Clone, Copy)]
pub(super) struct Export {
    pub(super) func: Func,
    /// The call with static types, if the signature has one.
    typed: Option<typed::Invoke>,
}

impl Copy {
    /// Calls a function that the plugin exports as part of a contract.
    ///
    /// # Errors
    ///
    /// The provider's error, a trap, or a call that does not match the export.
    pub fn contract(
        &mut self,
        contract: &str,
        version: &str,
        function: &str,
        args: &[Value],
    ) -> Result<Value, ContractError> {
        let Export { func, typed } = self.export(contract, version, function)?;
        let _running = arm(&mut self.store, &self.shared);
        if let Some(result) = typed.and_then(|call| call(func, &mut self.store, args)) {
            return result;
        }
        crate::plugin::host::val::fits(&func.ty(&self.store), args)?;
        let params: Vec<Val> = args.iter().map(to_val).collect();
        let mut results = [Val::Bool(false)];
        func.call(&mut self.store, &params, &mut results)
            .map_err(|e| ContractError::Trapped(format!("{e:#}")))?;
        let [result] = &results;
        from_result_val(result)
    }

    pub(super) fn export(
        &mut self,
        contract: &str,
        version: &str,
        function: &str,
    ) -> Result<Export, ContractError> {
        if let Some(export) = self.exports.get(contract).and_then(|c| c.get(function)) {
            return Ok(*export);
        }
        let bad = || ContractError::BadCall(format!("the plugin exports no {contract}.{function}"));
        let inst = self
            .instance
            .get_export_index(&mut self.store, None, &format!("{contract}@{version}"))
            .ok_or_else(bad)?;
        let idx = self
            .instance
            .get_export_index(&mut self.store, Some(&inst), function)
            .ok_or_else(bad)?;
        let func = self
            .instance
            .get_func(&mut self.store, idx)
            .ok_or_else(bad)?;
        let typed = typed::invoker(&func.ty(&self.store));
        let export = Export { func, typed };
        self.exports
            .entry(contract.to_owned())
            .or_default()
            .insert(function.to_owned(), export);
        Ok(export)
    }
}
