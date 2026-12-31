//! The host contract `host:permissions/write`: what a plugin allows and denies to a player
//! ([ADR-3528](../../../../docs/adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).

use crate::kernel::{ClientOp, PermissionEntries, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    _contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let ("set", [Value::Str(allow), Value::Str(deny)]) = (function, rest) else {
        return Err(bad(function));
    };
    let entries = PermissionEntries::read(allow, deny).map_err(failed)?;
    done(worlds.client_op(by, player, ClientOp::Permissions(entries)))
}
