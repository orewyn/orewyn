//! The host contracts `host:placeholders/read` and `write`
//! ([ADR-0378](../../../docs/adr/ADR-0378-placeholders.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call of `host:placeholders`; the player handle is the first argument of every
/// function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Handle(player), rest @ ..] = args else {
        return Err(bad(function));
    };
    let set = |name: &str, value: Option<&str>| {
        worlds
            .set_placeholder(by, *player, name, value)
            .map(|()| Value::Unit)
            .map_err(failed)
    };
    match (function, rest) {
        ("get", [Value::Str(keys)]) => worlds
            .placeholders(*player, keys)
            .map(Value::Str)
            .map_err(failed),
        ("set", [Value::Str(name), Value::Str(value)]) => set(name, Some(value)),
        ("clear", [Value::Str(name)]) => set(name, None),
        (f, _) => Err(bad(f)),
    }
}
