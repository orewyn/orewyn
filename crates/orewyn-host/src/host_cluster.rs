//! The host contract `host:cluster/services`: hands a call to the link to the
//! service instance
//! ([ADR-0455](../../../../docs/adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).

use std::sync::Arc;

use tokio::sync::mpsc::{Receiver, Sender as Queue, channel};
use wasmtime::component::LinkerInstance;

use crate::kernel::{Job, Worlds};
use crate::model::HostReply;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::later;
use crate::plugin::host::services::HostServices;

/// The most bytes of one cluster call, and of its answer: both cross the link
/// and are recorded.
pub const MAX_CALL_BYTES: usize = 256 * 1024;

/// The calls that wait to leave. Every plugin has at most
/// `Job::Cluster.limit()` open, and the other end takes them as they come.
const QUEUE: usize = 1024;

/// One call of a plugin, with the reply that waits for it.
pub struct ClusterCall {
    /// The contract that the call names.
    pub contract: String,
    /// The function of the contract.
    pub function: String,
    /// As `orewyn_shared::world::cluster::encode_args` writes them.
    pub args: Vec<u8>,
    /// Where the answer goes.
    pub reply: HostReply,
}

/// Where the calls of the plugins go. The default has nowhere, which is what a
/// replay needs: a call gets its ticket, and the recording holds the answer.
#[derive(Default, Clone)]
pub struct ClusterCalls {
    calls: Option<Queue<ClusterCall>>,
}

impl ClusterCalls {
    /// The calls, and the end that answers them.
    #[must_use]
    pub fn channel() -> (Self, Receiver<ClusterCall>) {
        let (calls, waiting) = channel(QUEUE);
        (Self { calls: Some(calls) }, waiting)
    }

    fn submit(&self, call: ClusterCall) -> Result<(), String> {
        match &self.calls {
            Some(calls) => calls
                .try_send(call)
                .map_err(|_| "too many cluster calls wait to leave".to_owned()),
            None => Ok(()),
        }
    }
}

/// Defines `call` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    later::link(def, function, "call the cluster", move |data, args| {
        call(&services, &worlds, data, args)
    })
}

fn call(
    services: &HostServices,
    worlds: &Worlds,
    data: &Ctx,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [
        Value::Str(contract),
        Value::Str(function),
        Value::Bytes(args),
    ] = args
    else {
        return Err(bad("call"));
    };
    let asked = &data.shared.manifest.permissions.cluster_services;
    if !asked.contains(contract) {
        return Err(failed(format!(
            "the manifest does not list `{contract}` in permissions.cluster-services"
        )));
    }
    if contract.len() + function.len() + args.len() > MAX_CALL_BYTES {
        return Err(failed(format!(
            "a cluster call is at most {MAX_CALL_BYTES} bytes"
        )));
    }
    let caller = &data.caller;
    let reply = later::open(worlds, caller, Job::Cluster)?;
    let ticket = reply.ticket;
    let call = ClusterCall {
        contract: contract.clone(),
        function: function.clone(),
        args: args.clone(),
        reply,
    };
    services.cluster.submit(call).map_err(|e| {
        worlds.end_job(&caller.plugin, Job::Cluster);
        failed(e)
    })?;
    Ok(Value::U64(ticket))
}
