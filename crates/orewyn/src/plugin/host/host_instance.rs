//! The host contracts `host:instance/read`, facts about the running instance, which do
//! not change within a tick, so decide may read them, and `host:instance/manage`, which
//! sets the ticks.

use std::sync::Arc;

use crate::model::InstanceFacts;
use crate::plugin::contracts::Value;
use crate::version::VERSION_NAME;
use wasmtime::component::{LinkerInstance, Val};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::bad;
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::{self, result_val};

/// Defines one function of the contract.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &HostServices,
) -> wasmtime::Result<()> {
    let offline = services.offline_mode;
    let name = services.instance_name.clone();
    let facts = Arc::clone(&services.facts);
    // A tuple is no value of a contract, so this one answers with the types of the component.
    if function == "ticking" {
        return def.func_new(function, move |_, _, _, r| {
            val::answer(r, ticking(&facts));
            Ok(())
        });
    }
    let read: fn(bool, &str, &InstanceFacts) -> Value = match function {
        "offline-mode" => |offline, _, _| Value::Bool(offline),
        "orewyn-version" => |_, _, _| Value::Str(env!("CARGO_PKG_VERSION").to_owned()),
        "minecraft-version" => |_, _, _| Value::Str(VERSION_NAME.to_owned()),
        "tick-time-micros" => |_, _, v| Value::U64(v.tick_micros().into()),
        "max-players" => |_, _, v| Value::U32(v.max_players()),
        "plugins" => |_, _, v| Value::Str(v.plugins()),
        "plugin-versions" => |_, _, v| Value::Str(v.plugin_versions()),
        "instance-name" => |_, name, _| Value::Str(name.to_owned()),
        other => return Err(bad(other).into()),
    };
    def.func_new(function, move |_, _, _, r| {
        val::answer(r, result_val(Ok(read(offline, &name, &facts))));
        Ok(())
    })
}

/// The `result<tuple<f32, bool, u32, u32>, string>` of `ticking`.
fn ticking(facts: &InstanceFacts) -> Val {
    let (rate, frozen, step, sprint) = facts.ticking();
    let row = [
        Val::Float32(rate),
        Val::Bool(frozen),
        Val::U32(step),
        Val::U32(sprint),
    ];
    Val::Result(Ok(Some(Box::new(Val::Tuple(row.into())))))
}
