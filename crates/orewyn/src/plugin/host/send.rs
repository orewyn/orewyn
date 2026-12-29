//! Answers `orewyn:plugin/send`: what a handler changes leaves the plugin at that call.

use std::sync::Arc;

use crate::kernel::{Sent, Worlds, WriteColumn};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::val::answer;
use wasmtime::StoreContextMut;
use wasmtime::component::{Linker, LinkerInstance, Val};

/// The interface that every plugin may import, with no permission.
pub(crate) const SEND: &str = "orewyn:plugin/send";

/// Where what a copy sends goes.
#[derive(Clone)]
pub(crate) enum To {
    /// The queue of the kernel.
    Kernel(Arc<Worlds>),
    /// A job copy, which changes nothing: the events that it raises are its answer.
    Job,
}

/// Whether the import `name` is one that asks the manifest for nothing, and links it: one of
/// types only, or this interface.
pub(super) fn needs_no_permission<F>(
    linker: &mut Linker<Ctx>,
    name: &str,
    funcs: &[(&str, F)],
    worlds: &Arc<Worlds>,
) -> Result<bool, String> {
    if funcs.is_empty() {
        return Ok(true); // types only
    }
    if name.split_once('@').map_or(name, |(c, _)| c) != SEND {
        return Ok(false);
    }
    let failed = |e| format!("linking `{name}`: {e}");
    let mut def = linker.instance(name).map_err(failed)?;
    for (f, _) in funcs {
        link(&mut def, f, To::Kernel(Arc::clone(worlds))).map_err(failed)?;
    }
    Ok(true)
}

/// Defines `function` of the interface.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    to: To,
) -> wasmtime::Result<()> {
    let name = function.to_owned();
    def.func_new(function, move |cx, _, params, results| {
        let done = match send(cx, &to, &name, params) {
            Ok(()) => Val::Result(Ok(None)),
            Err(why) => Val::Result(Err(Some(Box::new(Val::String(why))))),
        };
        answer(results, done);
        Ok(())
    })
}

fn send(
    mut cx: StoreContextMut<'_, Ctx>,
    to: &To,
    function: &str,
    params: &[Val],
) -> Result<(), String> {
    let data = cx.data_mut();
    let sent = match (function, params) {
        ("log", [Val::U8(level), Val::String(message)]) => {
            crate::plugin::logs::line(&data.caller.plugin, *level, message);
            return Ok(());
        }
        ("write", [Val::Record(column)]) => {
            may_send(data, "write")?;
            Sent::Write(write_column(column)?)
        }
        ("raise", [Val::String(event), Val::List(payload)]) => {
            may_send(data, "raise an event")?;
            Sent::Raise {
                event: event.clone(),
                payload: bytes(payload)?,
            }
        }
        _ => return Err(bad()),
    };
    match (to, sent) {
        (To::Kernel(worlds), sent) => worlds.send(&data.caller.plugin, sent),
        (To::Job, Sent::Raise { event, payload }) => {
            data.job_raised.push((event, payload));
            Ok(())
        }
        (To::Job, Sent::Write(_)) => Err("a job changes nothing".to_owned()),
    }
}

fn may_send(data: &Ctx, doing: &str) -> Result<(), String> {
    if data.deciding {
        return Err(format!(
            "a decide handler cannot {doing}: Decide is read-only"
        ));
    }
    if !data.sends {
        return Err(format!(
            "only a handler or system of the plugin's own tick can {doing}: not a contract call, a block hook or a state hook"
        ));
    }
    Ok(())
}

fn bad() -> String {
    "bad send call".to_owned()
}

fn bytes(list: &[Val]) -> Result<Vec<u8>, String> {
    let byte = |v: &Val| match v {
        Val::U8(b) => Ok(*b),
        _ => Err(bad()),
    };
    list.iter().map(byte).collect()
}

fn write_column(fields: &[(String, Val)]) -> Result<WriteColumn, String> {
    match fields {
        [
            (_, Val::String(query)),
            (_, Val::String(component)),
            (_, Val::List(data)),
        ] => Ok(WriteColumn {
            query: query.clone(),
            component: component.clone(),
            data: bytes(data)?,
        }),
        _ => Err(bad()),
    }
}
