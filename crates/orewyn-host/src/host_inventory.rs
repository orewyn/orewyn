//! The host contracts `host:inventory/read` and `write`
//! ([ADR-0339](../../../docs/adr/ADR-0339-plugins-change-inventories.md)).

use crate::kernel::{Sender, Worlds};
use crate::model::item::InventoryOp;
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_worlds::done;

use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_entities::any::uuid;
use crate::plugin::host::host_items::{kind, pack, read};

/// Answers one call of `host:inventory/write`; `shown` is the view of the call.
pub(crate) fn write(
    worlds: &Worlds,
    shown: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let stacks = |bytes: &[u8]| read(&data, bytes, None);
    let (player, op) = match (function, args) {
        ("set", [Value::Handle(p), Value::Bytes(b)]) => {
            return done(worlds.set_slots(shown, by, *p, stacks(b)?));
        }
        ("give" | "give-owned", [Value::Handle(p), Value::Bytes(b)]) => {
            let given = stacks(b)?.into_iter().filter_map(|s| s.1).collect();
            (p, InventoryOp::Give(given, function == "give-owned"))
        }
        ("take", [Value::Handle(p), Value::Str(item), Value::U32(count)]) => {
            let item = kind(&data, item)?.id;
            (
                p,
                InventoryOp::Take {
                    item,
                    count: *count,
                },
            )
        }
        ("clear", [Value::Handle(p)]) => (p, InventoryOp::Clear),
        ("select", [Value::Handle(p), Value::U8(slot)]) => {
            if *slot > 8 {
                return Err(failed("a hotbar slot is 0 to 8"));
            }
            (p, InventoryOp::Select(*slot))
        }
        ("set-container", [world, east, up, south, Value::Bytes(items)]) => {
            let (world, pos) = block(function, [world, east, up, south])?;
            return done(worlds.set_container(shown, by, world, pos, Some(stacks(items)?)));
        }
        ("clear-container", [world, east, up, south]) => {
            let (world, pos) = block(function, [world, east, up, south])?;
            return done(worlds.set_container(shown, by, world, pos, None));
        }
        ("set-slot", [Value::Str(entity), Value::Bytes(item)]) => {
            let read = stacks(item)?;
            let [(slot, stack)] = <[_; 1]>::try_from(read).map_err(|_| failed("one item"))?;
            let entity = uuid(entity)?;
            return done(worlds.set_item_slot(by, entity, slot, stack));
        }
        _ => return Err(bad(function)),
    };
    done(worlds.inventory_op(by, *player, op))
}

/// A world and a block position of it.
fn block(function: &str, args: [&Value; 4]) -> Result<(Handle, [i32; 3]), ContractError> {
    match args {
        [
            Value::Handle(world),
            Value::S32(east),
            Value::S32(up),
            Value::S32(south),
        ] => Ok((*world, [*east, *up, *south])),
        _ => Err(bad(function)),
    }
}

/// Answers one call of `host:inventory/read`.
pub(crate) fn answer(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let mut out = Vec::new();
    match (function, args) {
        ("slots", [Value::Str(entity)]) => {
            let ticket = worlds.read_item_slots(by, uuid(entity)?);
            return Ok(Value::U64(ticket.map_err(failed)?));
        }
        ("player", [Value::Handle(p)]) => {
            let carried = worlds.carried(*p).map_err(failed)?;
            pack(&mut out, carried.slots.iter().map(|(i, s)| (*i, s)));
        }
        ("selected", [Value::Handle(p)]) => {
            return Ok(Value::U8(worlds.carried(*p).map_err(failed)?.selected));
        }
        (
            "container",
            [
                Value::Handle(w),
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
            ],
        ) => {
            let (size, slots) = worlds.container(*w, [*x, *y, *z]).map_err(failed)?;
            out.push(size);
            pack(
                &mut out,
                slots.iter().filter_map(|(i, s)| Some((*i, s.as_ref()?))),
            );
        }
        _ => return Err(bad(function)),
    }
    Ok(Value::Bytes(out))
}
