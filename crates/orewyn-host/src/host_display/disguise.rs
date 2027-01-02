//! The functions of `host:display/write` that disguise players
//! ([ADR-3725](../../../../docs/adr/ADR-3725-plugins-show-a-player-as-another-entity.md)).

use crate::kernel::entities::sizes::living_size;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::{Sender, Worlds};
use crate::model::Disguise;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_npcs::look;

/// What a viewer is to see. A dragon's client numbers its parts after it, over the IDs of
/// other players.
fn disguise(worlds: &Worlds, kind: &str, data: &[u8]) -> Result<Disguise, ContractError> {
    let form = look::form(worlds, kind, data)?;
    let name = form.kind.and_then(|k| EntityKind(k).info()).map(|k| k.name);
    if name == Some("ender_dragon") {
        return Err(failed("a player cannot look like an ender dragon"));
    }
    let living = name.is_none_or(|name| living_size(name).is_some());
    Ok(Disguise { form, living })
}

/// Answers one call; `first` is the viewer, or the player itself for those that name no
/// viewer. `None` for another function.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    first: Handle,
    rest: &[Value],
) -> Option<Result<Value, ContractError>> {
    let (viewer, player, look) = match (function, rest) {
        ("disguise-player", [Value::Handle(p), Value::Str(k), Value::Bytes(d)]) => {
            (Some(first), *p, disguise(worlds, k, d).map(Some))
        }
        ("clear-player-disguise", [Value::Handle(p)]) => (Some(first), *p, Ok(None)),
        ("disguise-player-for-all", [Value::Str(k), Value::Bytes(d)]) => {
            (None, first, disguise(worlds, k, d).map(Some))
        }
        ("clear-player-disguise-for-all", []) => (None, first, Ok(None)),
        _ => return None,
    };
    let done = look.and_then(|look| {
        let set = worlds.set_disguise(by, viewer, player, look);
        set.map_err(failed)
    });
    Some(done.map(|()| Value::Unit))
}
