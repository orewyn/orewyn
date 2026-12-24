//! The host contract `host:instance/read`: facts about the running instance. They do
//! not change within a tick, so decide may read them.

use std::sync::Arc;

use crate::model::InstanceFacts;
use crate::plugin::contracts::Value;
use crate::version::VERSION_NAME;
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::result_val;

/// Defines one function of the contract.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &HostServices,
) -> wasmtime::Result<()> {
    let offline = services.offline_mode;
    let facts = Arc::clone(&services.facts);
    let answer: fn(bool, &InstanceFacts) -> Value = match function {
        "offline-mode" => |offline, _| Value::Bool(offline),
        "orewyn-version" => |_, _| Value::Str(env!("CARGO_PKG_VERSION").to_owned()),
        "minecraft-version" => |_, _| Value::Str(VERSION_NAME.to_owned()),
        "tick-time-micros" => |_, v| Value::U64(v.tick_micros().into()),
        "max-players" => |_, v| Value::U32(v.max_players()),
        "plugins" => |_, v| Value::Str(v.plugins()),
        other => return Err(bad(other).into()),
    };
    def.func_new(function, move |_, _, _, r| {
        r[0] = result_val(Ok(answer(offline, &facts)));
        Ok(())
    })
}
