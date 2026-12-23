//! The host contract `host:instance/read`: facts that the config of the instance sets.
//! They do not change while the instance runs, so decide may read them.

use orewyn_contracts::Value;
use wasmtime::component::LinkerInstance;

use crate::ctx::Ctx;
use crate::host_api::bad;
use crate::services::HostServices;
use crate::val::result_val;

/// Defines one function of the contract.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &HostServices,
) -> wasmtime::Result<()> {
    let answer = match function {
        "offline-mode" => Ok(Value::Bool(services.offline_mode)),
        other => Err(bad(other)),
    };
    def.func_new(function, move |_, _, _, r| {
        r[0] = result_val(answer.clone());
        Ok(())
    })
}
