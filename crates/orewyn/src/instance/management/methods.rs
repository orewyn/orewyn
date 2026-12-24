//! The methods of this build. One row of [`METHODS`] is one method: its
//! parameter, result and handler. `rpc.discover` is made from the table.

use std::pin::Pin;
use std::time::Duration;

use crate::model::{EdgeLink, ManagementCall, ManagementReply};
use crate::net::jsonrpc::{Call, RpcError};
use serde_json::Value;

use super::Links;
use super::lists::{self, Verb};
use super::params;
use super::schema::{
    INCOMING_IP_BAN, IP_BAN, KICK_PLAYER, OPERATOR, PLAYER, SERVER_STATE, SYSTEM_MESSAGE, Schema,
    USER_BAN, discover,
};
use super::server;

/// Time for the kernel to answer a call.
const CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Answered before the instance has started, as is [`DISCOVER`].
const STATUS: &str = "minecraft:server/status";
/// Not in the table: vanilla does not list it either.
const DISCOVER: &str = "minecraft:rpc.discover";

pub(super) type Reply<'a> = Pin<Box<dyn Future<Output = Result<Value, RpcError>> + Send + 'a>>;

/// One method.
pub(super) struct Method {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) param: Option<(&'static str, Schema)>,
    pub(super) result: (&'static str, Schema),
    handler: for<'a> fn(&'a Links, Option<Value>) -> Reply<'a>,
}

/// A row of the table: the name without `minecraft:`, the description, the
/// parameter, the result and the handler, with the values of vanilla.
macro_rules! methods {
    ($(
        $name:literal $description:literal
        $param:expr => $result:literal $type:expr,
        $handler:expr;
    )+) => {
        /// Every method that this build serves.
        pub(super) const METHODS: &[Method] = &[$(
            Method {
                name: concat!("minecraft:", $name),
                description: $description,
                param: $param,
                result: ($result, $type),
                handler: $handler,
            },
        )+];
    };
}

const PLAYERS: Schema = Schema::Array(&PLAYER);
const OPERATORS: Schema = Schema::Array(&OPERATOR);
const BANS: Schema = Schema::Array(&USER_BAN);
const IP_BANS: Schema = Schema::Array(&IP_BAN);
const INCOMING_IP_BANS: Schema = Schema::Array(&INCOMING_IP_BAN);
const KICKS: Schema = Schema::Array(&KICK_PLAYER);
const ADDRESSES: Schema = Schema::Array(&Schema::String);

/// The handler of one verb on one list.
macro_rules! list {
    ($list:ident, $verb:ident) => {
        |links, param| Box::pin(lists::$list(&links.kernel, Verb::$verb, param))
    };
}

methods! {
    "server/status" "Get server status"
        None => "status" SERVER_STATE,
        |links, _| Box::pin(server::status(links));
    "server/save" "Save server state"
        Some(("flush", Schema::Bool)) => "saving" Schema::Bool,
        |links, _| Box::pin(server::save(links));
    "server/stop" "Stop server"
        None => "stopping" Schema::Bool,
        |links, _| Box::pin(server::stop(links));
    "server/system_message" "Send a system message"
        Some(("message", SYSTEM_MESSAGE)) => "sent" Schema::Bool,
        |links, param| Box::pin(server::system_message(links, param));
    "serversettings/status_heartbeat_interval" "Get the interval in seconds between server status heartbeats"
        None => "seconds" Schema::Int,
        |links, _| Box::pin(async move { Ok(server::heartbeat(links)) });
    "serversettings/status_heartbeat_interval/set" "Set the interval in seconds between server status heartbeats"
        Some(("seconds", Schema::Int)) => "seconds" Schema::Int,
        |links, param| Box::pin(async move { server::set_heartbeat(links, param.as_ref()) });
    "players" "Get all connected players"
        None => "players" PLAYERS,
        |links, _| Box::pin(lists::players(&links.kernel));
    "players/kick" "Kick players"
        Some(("kick", KICKS)) => "kicked" PLAYERS,
        |links, param| Box::pin(lists::kick(&links.kernel, param));
    "allowlist" "Get the allowlist"
        None => "allowlist" PLAYERS, list!(allowlist, Get);
    "allowlist/set" "Set the allowlist"
        Some(("players", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Set);
    "allowlist/add" "Add players to allowlist"
        Some(("add", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Add);
    "allowlist/remove" "Remove players from allowlist"
        Some(("remove", PLAYERS)) => "allowlist" PLAYERS, list!(allowlist, Remove);
    "allowlist/clear" "Clear all players in allowlist"
        None => "allowlist" PLAYERS, list!(allowlist, Clear);
    "operators" "Get all oped players"
        None => "operators" OPERATORS, list!(operators, Get);
    "operators/set" "Set all oped players"
        Some(("operators", OPERATORS)) => "operators" OPERATORS, list!(operators, Set);
    "operators/add" "Op players"
        Some(("add", OPERATORS)) => "operators" OPERATORS, list!(operators, Add);
    "operators/remove" "Deop players"
        Some(("remove", PLAYERS)) => "operators" OPERATORS, list!(operators, Remove);
    "operators/clear" "Deop all players"
        None => "operators" OPERATORS, list!(operators, Clear);
    "bans" "Get the ban list"
        None => "banlist" BANS, list!(bans, Get);
    "bans/set" "Set the banlist"
        Some(("bans", BANS)) => "banlist" BANS, list!(bans, Set);
    "bans/add" "Add players to ban list"
        Some(("add", BANS)) => "banlist" BANS, list!(bans, Add);
    "bans/remove" "Remove players from ban list"
        Some(("remove", PLAYERS)) => "banlist" BANS, list!(bans, Remove);
    "bans/clear" "Clear all players in ban list"
        None => "banlist" BANS, list!(bans, Clear);
    "ip_bans" "Get the ip ban list"
        None => "banlist" IP_BANS, list!(ip_bans, Get);
    "ip_bans/set" "Set the ip banlist"
        Some(("banlist", IP_BANS)) => "banlist" IP_BANS, list!(ip_bans, Set);
    "ip_bans/add" "Add ip to ban list"
        Some(("add", INCOMING_IP_BANS)) => "banlist" IP_BANS, list!(ip_bans, Add);
    "ip_bans/remove" "Remove ip from ban list"
        Some(("ip", ADDRESSES)) => "banlist" IP_BANS, list!(ip_bans, Remove);
    "ip_bans/clear" "Clear all ips in ban list"
        None => "banlist" IP_BANS, list!(ip_bans, Clear);
}

pub(super) async fn ask(
    kernel: &EdgeLink,
    call: ManagementCall,
) -> Result<ManagementReply, RpcError> {
    match tokio::time::timeout(CALL_TIMEOUT, kernel.manage(call)).await {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(_)) | Err(_) => Err(RpcError::internal("The instance did not answer")),
    }
}

/// Runs one request.
pub(super) async fn run(links: &Links, call: Call) -> Result<Value, RpcError> {
    if call.method == DISCOVER {
        params::read(None, call.params)?;
        return Ok(discover(METHODS));
    }
    let method = METHODS
        .iter()
        .find(|m| m.name == call.method)
        .ok_or_else(|| RpcError::method_not_found(&call.written))?;
    // As vanilla before its server exists: only the discovery, and the status.
    if !links.control.started() && method.name != STATUS {
        let data = format!(
            "Method cannot be dispatched pre server initialization: {}",
            call.written
        );
        return Err(RpcError::invalid_request(Some(data)));
    }
    let param = params::read(method.param, call.params)?;
    (method.handler)(links, param).await
}
