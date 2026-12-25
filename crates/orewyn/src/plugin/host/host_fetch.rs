//! The host contract `host:http/send`: asks the instance to send a request beside the
//! tick and gives the answer back to the copy that asked
//! ([ADR i0528](../../../../docs/adr/i0528-plugins-send-http-requests.md)).

use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::fetch::{MAX_SENT_BODY, Outcome, Outgoing, encode};
use wasmtime::component::LinkerInstance;

use crate::kernel::{Job, Sender, Worlds};
use crate::model::{EdgeLink, Fetcher, HostReply};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::services::HostServices;

/// The sending of requests as plugins reach it. The default sends nothing: a request gets
/// its ticket and no answer, which is what a replay needs, because the recording holds
/// the answers.
#[derive(Default)]
pub struct PluginFetch {
    live: Option<(Arc<dyn Fetcher>, EdgeLink)>,
}

impl PluginFetch {
    /// Plugins send through `fetcher`; the answers go to the kernel through `link`.
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>, link: EdgeLink) -> Self {
        Self {
            live: Some((fetcher, link)),
        }
    }

    fn submit(&self, request: Outgoing, mut reply: Box<HostReply>) {
        let Some((fetcher, link)) = &self.live else {
            return;
        };
        let link = link.clone();
        let plugin = reply.plugin.clone();
        fetcher.fetch(
            &plugin,
            request,
            Box::new(move |outcome: Outcome| {
                reply.bytes = encode(&outcome);
                // A plugin waits for the reply, so a full queue is tried again.
                while let Err(back) = link.fetched(reply) {
                    reply = back;
                    std::thread::sleep(Duration::from_millis(5));
                }
            }),
        );
    }
}

/// Defines `send` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds, f) = (
        Arc::clone(services),
        Arc::clone(worlds),
        function.to_owned(),
    );
    crate::plugin::host::later::link(def, function, "send a request", move |data, args| {
        let request = outgoing(&f, args)?;
        let caller = &data.caller;
        let ticket = worlds
            .open_job(
                &Sender {
                    plugin: &caller.plugin,
                    world: caller.world.as_deref(),
                    region: caller.region,
                },
                Job::Fetch,
            )
            .map_err(failed)?;
        let reply = Box::new(HostReply {
            plugin: caller.plugin.clone(),
            world: caller.world.clone().unwrap_or_default(),
            region: caller.region,
            ticket,
            bytes: Vec::new(),
        });
        services.fetch.submit(request, reply);
        Ok(Value::U64(ticket))
    })
}

/// The request of a call. The config decides later where it may go.
fn outgoing(function: &str, args: &[Value]) -> Result<Outgoing, ContractError> {
    let ("send", [Value::Bytes(bytes)]) = (function, args) else {
        return Err(bad(function));
    };
    let request: Outgoing = orewyn_shared::world::db::decode(bytes).ok_or_else(|| bad(function))?;
    if request.body.len() > MAX_SENT_BODY {
        return Err(failed("the body is over 1 MiB"));
    }
    Ok(request)
}
