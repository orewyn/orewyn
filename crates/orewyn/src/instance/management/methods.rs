//! The methods of this build. One row of [`METHODS`] is one method: its
//! parameter, result and handler. `rpc.discover` is made from the table.

use std::pin::Pin;
use std::time::Duration;

use crate::model::{EdgeLink, ManagementCall, ManagementReply};
use crate::net::jsonrpc::{Call, RpcError};
use serde_json::{Map, Value, json};

use super::params;
use super::schema::{SERVER_STATE, Schema, discover};

/// Time for the kernel to answer a call.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Not in the table: vanilla does not list it either.
const DISCOVER: &str = "minecraft:rpc.discover";

type Reply<'a> = Pin<Box<dyn Future<Output = Result<Value, RpcError>> + Send + 'a>>;

/// One method.
pub(super) struct Method {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) param: Option<(&'static str, Schema)>,
    pub(super) result: (&'static str, Schema),
    handler: for<'a> fn(&'a EdgeLink, Option<Value>) -> Reply<'a>,
}

/// Every method that this build serves.
pub(super) const METHODS: &[Method] = &[Method {
    name: "minecraft:server/status",
    description: "Get server status",
    param: None,
    result: ("status", SERVER_STATE),
    handler: |kernel, _| Box::pin(status(kernel)),
}];

async fn ask(kernel: &EdgeLink, call: ManagementCall) -> Result<ManagementReply, RpcError> {
    match tokio::time::timeout(CALL_TIMEOUT, kernel.manage(call)).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(_)) | Err(_) => Err(RpcError::internal("The instance did not answer")),
    }
}

async fn status(kernel: &EdgeLink) -> Result<Value, RpcError> {
    let ManagementReply::Status(players) = ask(kernel, ManagementCall::Status).await?;
    let mut status = Map::new();
    status.insert("started".to_owned(), Value::Bool(true));
    // Vanilla leaves an empty list out.
    if !players.is_empty() {
        status.insert("players".to_owned(), json!(players));
    }
    let version = json!({
        "name": crate::version::VERSION_NAME,
        "protocol": crate::version::PROTOCOL_VERSION,
    });
    status.insert("version".to_owned(), version);
    Ok(Value::Object(status))
}

/// Runs one request.
pub(super) async fn run(kernel: &EdgeLink, call: Call) -> Result<Value, RpcError> {
    if call.method == DISCOVER {
        params::read(None, call.params)?;
        return Ok(discover(METHODS));
    }
    let method = METHODS
        .iter()
        .find(|m| m.name == call.method)
        .ok_or_else(|| RpcError::method_not_found(&call.written))?;
    let param = params::read(method.param, call.params)?;
    (method.handler)(kernel, param).await
}
