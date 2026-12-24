//! Links the host functions that only start a job: the answer comes in a later tick, so a
//! decide handler cannot call them.

use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::val::{result_val, to_value};

/// Defines `function`. `doing` completes "a decide handler cannot ...".
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    doing: &'static str,
    start: impl Fn(&Ctx, &[Value]) -> Result<Value, ContractError> + Send + Sync + 'static,
) -> wasmtime::Result<()> {
    def.func_new(function, move |cx, _, params, results| {
        let data = cx.data();
        let answer = if data.deciding {
            Err(ContractError::Failed(format!(
                "a decide handler cannot {doing}"
            )))
        } else {
            params
                .iter()
                .map(to_value)
                .collect::<Result<Vec<_>, _>>()
                .map_err(ContractError::BadCall)
                .and_then(|args| start(data, &args))
        };
        if let Some(result) = results.first_mut() {
            *result = result_val(answer);
        }
        Ok(())
    })
}
