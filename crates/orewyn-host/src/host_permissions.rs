//! The host contract `host:permissions/write`: what a plugin allows and denies to a player
//! ([ADR-3528](../../../../docs/adr/ADR-3528-plugins-allow-and-deny-permissions-to-players.md)).

use std::sync::LazyLock;

use crate::kernel::{ClientOp, Expressions, PermissionEntries, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;

/// The expressions of every player, so that those who share one share what is compiled.
static EXPRESSIONS: LazyLock<Expressions> = LazyLock::new(Expressions::default);

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    _contract: &str,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let (
        "set",
        [
            Value::Str(allow),
            Value::Str(deny),
            Value::Str(allow_matching),
            Value::Str(deny_matching),
        ],
    ) = (function, rest)
    else {
        return Err(bad(function));
    };
    let names = [allow.as_str(), deny.as_str()];
    let expressions = [allow_matching.as_str(), deny_matching.as_str()];
    let entries = PermissionEntries::read(names, expressions, &EXPRESSIONS).map_err(failed)?;
    done(worlds.client_op(by, player, ClientOp::Permissions(entries)))
}
