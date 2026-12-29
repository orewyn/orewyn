//! The functions that hide, show and outline: of players in `host:display`, of NPCs in
//! `host:npcs` and of entities in `host:entities`
//! ([ADR-0363](../../../docs/adr/ADR-0363-plugins-hide-entities-from-viewers.md),
//! [ADR-0383](../../../docs/adr/ADR-0383-plugins-outline-entities-for-viewers.md)).

use crate::kernel::{Hide, Look, Sender, Sight, Worlds};
use crate::model::team_color_index;
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_api::failed;

/// `unlist` takes a player's tab entry too.
fn hidden(unlist: bool) -> Look {
    Look::Sight(if unlist {
        Sight::Unlisted
    } else {
        Sight::Hidden
    })
}

const SHOWN: Look = Look::Sight(Sight::Shown);
const NO_OUTLINE: Look = Look::Outline(None);

fn outline(color: &str) -> Result<Look, ContractError> {
    let color = team_color_index(color);
    let color = color.ok_or_else(|| failed("no such outline colour"))?;
    Ok(Look::Outline(Some(color)))
}

fn set(
    worlds: &Worlds,
    by: &Sender<'_>,
    viewer: Option<Handle>,
    what: Hide,
    look: Result<Look, ContractError>,
) -> Result<Value, ContractError> {
    let done = worlds.set_look(by, viewer, what, look?);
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
    let (viewer, target, look) = match (function, rest) {
        ("hide-player", [Value::Handle(t), Value::Bool(u)]) => (Some(first), *t, Ok(hidden(*u))),
        ("show-player", [Value::Handle(t)]) => (Some(first), *t, Ok(SHOWN)),
        ("hide-player-from-all", [Value::Bool(u)]) => (None, first, Ok(hidden(*u))),
        ("show-player-to-all", []) => (None, first, Ok(SHOWN)),
        ("outline-player", [Value::Handle(t), Value::Str(c)]) => (Some(first), *t, outline(c)),
        ("clear-player-outline", [Value::Handle(t)]) => (Some(first), *t, Ok(NO_OUTLINE)),
        ("outline-player-for-all", [Value::Str(c)]) => (None, first, outline(c)),
        ("clear-player-outline-for-all", []) => (None, first, Ok(NO_OUTLINE)),
        _ => return None,
    };
    Some(set(worlds, by, viewer, Hide::Player(target), look))
}

/// The hiding and outlining functions of `host:npcs/write` and `host:entities/write`;
/// `what` makes the subject of their number.
pub(super) fn numbered(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    rest: &[Value],
    what: impl Fn(u32) -> Hide,
) -> Option<Result<Value, ContractError>> {
    let (number, viewer, look) = match (function, rest) {
        ("hide", [Value::U32(n), Value::Handle(v)]) => (*n, Some(*v), Ok(hidden(false))),
        ("show", [Value::U32(n), Value::Handle(v)]) => (*n, Some(*v), Ok(SHOWN)),
        ("hide-from-all", [Value::U32(n)]) => (*n, None, Ok(hidden(false))),
        ("show-to-all", [Value::U32(n)]) => (*n, None, Ok(SHOWN)),
        ("outline", [Value::U32(n), Value::Handle(v), Value::Str(c)]) => (*n, Some(*v), outline(c)),
        ("clear-outline", [Value::U32(n), Value::Handle(v)]) => (*n, Some(*v), Ok(NO_OUTLINE)),
        ("outline-for-all", [Value::U32(n), Value::Str(c)]) => (*n, None, outline(c)),
        ("clear-outline-for-all", [Value::U32(n)]) => (*n, None, Ok(NO_OUTLINE)),
        _ => return None,
    };
    Some(set(worlds, by, viewer, what(number), look))
}
