//! The host contract `host:telemetry/write`: log lines, metrics and spans of a plugin. It
//! changes nothing that a plugin can see, so a decide handler and a job may call it too.

use orewyn_shared::world::db::decode;
use orewyn_shared::world::telemetry::Attribute;
use wasmtime::component::LinkerInstance;
use wasmtime::component::types::ComponentFunc;

use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;
use crate::plugin::host::typed;

/// Defines `function`.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    ty: &ComponentFunc,
) -> wasmtime::Result<()> {
    let name = function.to_owned();
    typed::link(def, function, ty, move |cx, args| {
        call(cx.data(), &name, args)
    })
    .unwrap_or_else(|| Err(wasmtime::Error::msg("its signature is not the contract's")))
}

fn call(data: &Ctx, function: &str, args: &[Value]) -> Result<Value, ContractError> {
    let (to, plugin) = (&data.shared.telemetry, data.caller.plugin.as_str());
    let attributes = |bytes: &[u8]| decode::<Vec<Attribute>>(bytes).ok_or_else(|| bad(function));
    match (function, args) {
        ("log", [Value::U8(level), Value::Str(message), Value::Bytes(own)]) => {
            to.log(plugin, &data.spans, *level, message, attributes(own)?);
        }
        ("measure", [Value::Bytes(measurement)]) => {
            to.measure(plugin, decode(measurement).ok_or_else(|| bad(function))?);
        }
        ("open-span", [Value::Str(name), Value::Bytes(own)]) => {
            let id = to.open(plugin, &data.spans, name, attributes(own)?);
            return Ok(Value::U32(id));
        }
        ("close-span", [Value::U32(id), Value::Str(error), Value::Bytes(own)]) => {
            to.close(plugin, &data.spans, *id, error, attributes(own)?);
        }
        _ => return Err(bad(function)),
    }
    Ok(Value::Unit)
}
