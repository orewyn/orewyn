//! Links the host functions that only start a job: the answer comes in a later tick, so a
//! decide handler cannot call them.

use std::time::Duration;

use wasmtime::component::LinkerInstance;

use crate::kernel::{Job, Sender, Worlds};
use crate::model::HostReply;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::{Caller, Ctx};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::val::{self, result_val, to_value};

/// Defines `function`. `doing` completes "a decide handler cannot ...".
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    doing: &'static str,
    start: impl Fn(&Ctx, &[Value]) -> Result<Value, ContractError> + Send + Sync + 'static,
) -> wasmtime::Result<()> {
    def.func_new(function, move |cx, _, params, results| {
        let data = cx.data();
        let answered = if data.deciding {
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
        val::answer(results, result_val(answered));
        Ok(())
    })
}

/// Counts a job of `caller` and gives the reply that its answer goes into, still empty.
pub(crate) fn open(worlds: &Worlds, caller: &Caller, job: Job) -> Result<HostReply, ContractError> {
    let sender = Sender {
        plugin: &caller.plugin,
        world: caller.world.as_deref(),
        region: caller.region,
    };
    Ok(HostReply {
        ticket: worlds.open_job(&sender, job).map_err(failed)?,
        plugin: caller.plugin.clone(),
        world: caller.world.clone().unwrap_or_default(),
        region: caller.region,
        bytes: Vec::new(),
    })
}

/// Sends a reply. A plugin waits for it, so a full queue is tried again.
pub(crate) fn deliver(
    mut reply: Box<HostReply>,
    send: impl Fn(Box<HostReply>) -> Result<(), Box<HostReply>>,
) {
    while let Err(back) = send(reply) {
        reply = back;
        std::thread::sleep(Duration::from_millis(5));
    }
}
