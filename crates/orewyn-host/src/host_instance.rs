//! The host contracts `host:instance/read`, facts about the running instance, which come
//! from the view of the call, so decide may read them, and `host:instance/manage`, which
//! sets the ticks.

use std::sync::Arc;

use crate::kernel::Worlds;
use crate::model::InstanceFacts;
use crate::plugin::contracts::Value;
use crate::version::VERSION_NAME;
use wasmtime::component::{LinkerInstance, Val};

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{INSTANCE, bad};
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::{self, result_val};

/// The proxy holds the connections of a game instance, and so the idle timeout.
const IDLE_TIMEOUT: &str = "set-idle-timeout";

/// Whether [`link`] defines the function: those of `host:instance/read`, and the idle
/// timeout on a game instance of a cluster.
pub(crate) fn answers(contract: &str, function: &str, services: &HostServices) -> bool {
    contract == INSTANCE
        || (services.game_instance
            && contract == "host:instance/operate"
            && function == IDLE_TIMEOUT)
}

/// Defines one function of the contract.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &HostServices,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let offline = services.offline_mode;
    let name = services.instance_name.clone();
    let worlds = Arc::clone(worlds);
    let facts = move |data: &Ctx| {
        let view = data.reading.of(&worlds, &data.caller.plugin);
        view.instance_facts()
    };
    if function == IDLE_TIMEOUT {
        return def.func_wrap(function, |_, (_,): (u32,)| {
            let why = "a game instance has no idle timeout: the proxy holds the connections";
            Ok((Err::<(), String>(why.to_owned()),))
        });
    }
    // A tuple is no value of a contract, so this one answers with the types of the component.
    if function == "ticking" {
        return def.func_new(function, move |cx, _, _, r| {
            val::answer(r, ticking(&facts(cx.data())));
            Ok(())
        });
    }
    let read: fn(bool, &str, &InstanceFacts) -> Value = match function {
        "offline-mode" => |offline, _, _| Value::Bool(offline),
        "orewyn-version" => |_, _, _| Value::Str(env!("CARGO_PKG_VERSION").to_owned()),
        "minecraft-version" => |_, _, _| Value::Str(VERSION_NAME.to_owned()),
        "tick-time-micros" => |_, _, v| Value::U64(v.tick_micros.into()),
        "max-players" => |_, _, v| Value::U32(v.max_players),
        "plugins" => |_, _, v| Value::Str(v.plugins.to_string()),
        "plugin-versions" => |_, _, v| Value::Str(v.plugin_versions.to_string()),
        "instance-name" => |_, name, _| Value::Str(name.to_owned()),
        "autosave" => |_, _, v| Value::Bool(v.autosave),
        other => return Err(bad(other).into()),
    };
    def.func_new(function, move |cx, _, _, r| {
        val::answer(r, result_val(Ok(read(offline, &name, &facts(cx.data())))));
        Ok(())
    })
}

/// The `result<tuple<f32, bool, u32, u32>, string>` of `ticking`.
fn ticking(facts: &InstanceFacts) -> Val {
    let row = [
        Val::Float32(facts.tick_rate),
        Val::Bool(facts.frozen),
        Val::U32(facts.step_ticks),
        Val::U32(facts.sprint_ticks),
    ];
    Val::Result(Ok(Some(Box::new(Val::Tuple(row.into())))))
}
