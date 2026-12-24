//! The host contract `host:database/query`: the linker gives each plugin the
//! queue of its own tables ([ADR 0241](../../../docs/adr/0241-the-database-is-a-host-service.md)).

use std::sync::Arc;

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use wasmtime::component::LinkerInstance;

use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::db::Queue;
use crate::plugin::host::services::HostServices;
use crate::plugin::host::val::{result_val, to_value};

/// Defines `submit` for one plugin.
pub(crate) fn link(
    def: &mut LinkerInstance<'_, Ctx>,
    function: &str,
    queue: Option<Arc<Queue>>,
    services: &Arc<HostServices>,
    worlds: &Arc<Worlds>,
) -> wasmtime::Result<()> {
    let (services, worlds) = (Arc::clone(services), Arc::clone(worlds));
    def.func_new(function, move |cx, _, params, results| {
        let data = cx.data();
        let answer = if data.deciding {
            Err(ContractError::Failed(
                "a decide handler cannot use the database".to_owned(),
            ))
        } else {
            params
                .first()
                .ok_or_else(|| "no request".to_owned())
                .and_then(to_value)
                .map_err(ContractError::BadCall)
                .and_then(|request| {
                    submit(
                        &services.database,
                        queue.as_deref(),
                        &worlds,
                        data,
                        &request,
                    )
                    .map_err(ContractError::Failed)
                })
        };
        if let Some(result) = results.first_mut() {
            *result = result_val(answer);
        }
        Ok(())
    })
}

fn submit(
    database: &crate::plugin::host::db::PluginDb,
    queue: Option<&Queue>,
    worlds: &Worlds,
    data: &Ctx,
    request: &Value,
) -> Result<Value, String> {
    let Value::Bytes(bytes) = request else {
        return Err("the request is not bytes".to_owned());
    };
    let caller = &data.caller;
    let ticket = worlds.reply_ticket(&Sender {
        plugin: &caller.plugin,
        world: caller.world.as_deref(),
        region: caller.region,
    })?;
    database.submit(queue, caller, ticket, bytes)?;
    Ok(Value::U64(ticket))
}
