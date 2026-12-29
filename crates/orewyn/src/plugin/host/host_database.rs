//! The host contract `host:database/query`: the linker gives each plugin the
//! queue of its own tables ([ADR-0171](../../../docs/adr/ADR-0171-the-database-is-a-host-service.md)).

use std::sync::Arc;

use crate::kernel::{Sender, Worlds};
use wasmtime::StoreContextMut;
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::db::Queue;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::services::HostServices;

/// Defines `submit` for one plugin. Its types are static: a request can be large, and as
/// dynamic values each byte of it would be one `Val`
/// ([ADR-0526](../../../docs/adr/ADR-0526-a-memory-limit-holds-for-the-whole-copy.md)).
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    queue: Option<Arc<Queue>>,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    def.func_wrap(
        function,
        move |cx: StoreContextMut<'_, Ctx>, (request,): (Vec<u8>,)| {
            let data = cx.data();
            let answered = if data.deciding {
                Err("a decide handler cannot use the database".to_owned())
            } else {
                submit(
                    &services.database,
                    queue.as_deref(),
                    &worlds,
                    data,
                    &request,
                )
            };
            Ok((answered.map_err(|why| failed(why).to_string()),))
        },
    )
}

fn submit(
    database: &crate::plugin::host::db::PluginDb,
    queue: Option<&Queue>,
    worlds: &Worlds,
    data: &Ctx,
    request: &[u8],
) -> Result<u64, String> {
    let caller = &data.caller;
    let ticket = worlds.reply_ticket(&Sender {
        plugin: &caller.plugin,
        call: caller.call,
    })?;
    database.submit(
        queue,
        &caller.plugin,
        ticket,
        worlds.await_answer(),
        request,
    )?;
    Ok(ticket)
}
