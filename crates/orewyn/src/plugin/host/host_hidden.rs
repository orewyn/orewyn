//! The functions that hide and show: of players in `host:display`, of NPCs in
//! `host:npcs` and of entities in `host:entities`
//! ([ADR i0516](../../../docs/adr/i0516-plugins-hide-entities-from-viewers.md)).

use crate::kernel::{Hide, Sender, Sight, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_api::failed;

/// `unlist` takes a player's tab entry too.
fn hidden(unlist: bool) -> Sight {
    if unlist {
        Sight::Unlisted
    } else {
        Sight::Hidden
    }
}

fn set(
    worlds: &Worlds,
    by: &Sender<'_>,
    viewer: Option<Handle>,
    what: Hide,
    sight: Sight,
) -> Result<Value, ContractError> {
    let done = worlds.set_sight(by, viewer, what, sight);
    done.map(|()| Value::Unit).map_err(failed)
}

/// The player functions of `host:display/write`; `first` is the viewer, or the player
/// itself for those that name no viewer.
pub(super) fn player(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    first: Handle,
    rest: &[Value],
) -> Option<Result<Value, ContractError>> {
    let (viewer, target, sight) = match (function, rest) {
        ("hide-player", [Value::Handle(t), Value::Bool(u)]) => (Some(first), *t, hidden(*u)),
        ("show-player", [Value::Handle(t)]) => (Some(first), *t, Sight::Shown),
        ("hide-player-from-all", [Value::Bool(u)]) => (None, first, hidden(*u)),
        ("show-player-to-all", []) => (None, first, Sight::Shown),
        _ => return None,
    };
    Some(set(worlds, by, viewer, Hide::Player(target), sight))
}

/// The `hide`, `show`, `hide-from-all` and `show-to-all` functions of `host:npcs/write`
/// and `host:entities/write`; `what` makes the subject of their number.
pub(super) fn numbered(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    rest: &[Value],
    what: impl Fn(u32) -> Hide,
) -> Option<Result<Value, ContractError>> {
    let (number, viewer, sight) = match (function, rest) {
        ("hide", [Value::U32(n), Value::Handle(v)]) => (*n, Some(*v), Sight::Hidden),
        ("show", [Value::U32(n), Value::Handle(v)]) => (*n, Some(*v), Sight::Shown),
        ("hide-from-all", [Value::U32(n)]) => (*n, None, Sight::Hidden),
        ("show-to-all", [Value::U32(n)]) => (*n, None, Sight::Shown),
        _ => return None,
    };
    Some(set(worlds, by, viewer, what(number), sight))
}
