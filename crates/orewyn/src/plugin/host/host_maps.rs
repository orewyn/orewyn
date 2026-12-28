//! The host contract `host:maps/write`
//! ([ADR-0764](../../../../../docs/adr/ADR-0764-a-plugin-makes-the-new-map.md)).

use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;
use orewyn_shared::world::db;
use orewyn_shared::world::maps::Cursor;

fn cursors(data: &[u8]) -> Result<Vec<Cursor>, ContractError> {
    db::decode(data).ok_or_else(|| failed("the cursors are not readable".to_owned()))
}

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        (
            "create",
            [
                Value::Handle(w),
                Value::S32(x),
                Value::S32(z),
                Value::U8(scale),
            ],
        ) => worlds
            .create_map(by, *w, [*x, *z], *scale)
            .map(Value::S32)
            .map_err(failed),
        (
            "draw",
            [
                Value::S32(map),
                Value::U8(x),
                Value::U8(y),
                Value::U8(width),
                Value::Bytes(colors),
            ],
        ) => done(worlds.draw_map(by, None, *map, [*x, *y, *width], colors.clone())),
        (
            "draw-for",
            [
                Value::Handle(viewer),
                Value::S32(map),
                Value::U8(x),
                Value::U8(y),
                Value::U8(width),
                Value::Bytes(colors),
            ],
        ) => done(worlds.draw_map(by, Some(*viewer), *map, [*x, *y, *width], colors.clone())),
        ("cursors", [Value::S32(map), Value::Bytes(data)]) => {
            done(worlds.map_cursors(by, None, *map, cursors(data)?))
        }
        ("cursors-for", [Value::Handle(viewer), Value::S32(map), Value::Bytes(data)]) => {
            done(worlds.map_cursors(by, Some(*viewer), *map, cursors(data)?))
        }
        ("set-tracking", [Value::S32(map), Value::Bool(tracking)]) => {
            done(worlds.map_tracking(by, *map, *tracking))
        }
        ("info", [Value::S32(map)]) => worlds
            .map_info(*map)
            .map(|info| Value::Bytes(db::encode(&info)))
            .map_err(failed),
        _ => Err(bad(function)),
    }
}
