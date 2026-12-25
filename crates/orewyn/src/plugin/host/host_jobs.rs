//! The host contract `host:jobs/run`: hands the input of a job to the job pool.

use std::sync::Arc;

use crate::kernel::{Job, ScopeContext, Sender, Worlds};
use crate::model::HostReply;
use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::jobs::{MAX_BYTES, Work};
use crate::plugin::host::services::HostServices;

/// Defines `start` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    crate::plugin::host::later::link(def, function, "start a job", move |data, args| {
        start(&services, &worlds, data, args)
    })
}

fn start(
    services: &HostServices,
    worlds: &Worlds,
    data: &Ctx,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Bytes(input)] = args else {
        return Err(bad("start"));
    };
    if input.len() > MAX_BYTES {
        return Err(failed(format!(
            "the input of a job is at most {MAX_BYTES} bytes"
        )));
    }
    let caller = &data.caller;
    let ticket = worlds
        .open_job(
            &Sender {
                plugin: &caller.plugin,
                world: caller.world.as_deref(),
                region: caller.region,
            },
            Job::Compute,
        )
        .map_err(failed)?;
    let work = Work {
        shared: Arc::clone(&data.shared),
        context: ScopeContext::instance(),
        input: input.clone(),
        reply: HostReply {
            plugin: caller.plugin.clone(),
            world: caller.world.clone().unwrap_or_default(),
            region: caller.region,
            ticket,
            bytes: Vec::new(),
        },
    };
    services.jobs.submit(work).map_err(|e| {
        worlds.end_job(&caller.plugin, Job::Compute);
        failed(e)
    })?;
    Ok(Value::U64(ticket))
}
