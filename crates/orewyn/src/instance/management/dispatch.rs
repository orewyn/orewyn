//! One request to its method of [`METHODS`](super::methods::METHODS).

use crate::net::jsonrpc::{Call, RpcError};
use serde_json::Value;

use super::Links;
use super::params;
use super::schema::discover;
use super::served::served;

/// Answered before the instance has started, as is [`DISCOVER`].
const STATUS: &str = "minecraft:server/status";
/// Following the log answers before the start too, to show how it goes.
const LOG: &str = "orewyn:log/";
/// Not in the table: vanilla does not list it either.
const DISCOVER: &str = "minecraft:rpc.discover";

/// Runs one request.
pub(super) async fn run(links: &Links, call: Call) -> Result<Value, RpcError> {
    if call.method == DISCOVER {
        params::read(None, call.params)?;
        return Ok(discover(served(links.front)));
    }
    let method = served(links.front)
        .find(|m| m.name == call.method)
        .ok_or_else(|| RpcError::method_not_found(&call.written))?;
    // As vanilla before its server exists: only the discovery, and the status.
    let early = method.name == STATUS || method.name.starts_with(LOG);
    if !links.control.started() && !early {
        let data = format!(
            "Method cannot be dispatched pre server initialization: {}",
            call.written
        );
        return Err(RpcError::invalid_request(Some(data)));
    }
    let param = params::read(method.param, call.params)?;
    (method.handler)(links, param).await
}
