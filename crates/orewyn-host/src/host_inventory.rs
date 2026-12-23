//! The host contracts `host:inventory/read` and `write`
//! ([ADR 0693](../../../docs/adr/0693-plugins-change-inventories-with-relative-and-slot-writes.md)).

use orewyn_contracts::{ContractError, Value};
use orewyn_kernel::{Sender, Worlds};
use orewyn_model::item::InventoryOp;

use crate::host_api::{bad, failed};
use crate::host_items::{kind, pack, read};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    contract: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    if contract == "host:inventory/read" {
        return answer(worlds, function, args);
    }
    let data = worlds.item_data().map_err(failed)?;
    let stacks = |bytes: &[u8]| read(&data, bytes, None);
    let done = |r: Result<(), String>| r.map(|()| Value::Unit).map_err(failed);
    let (player, op) = match (function, args) {
        ("set", [Value::Handle(p), Value::Bytes(b)]) => {
            return done(worlds.set_slots(by, *p, stacks(b)?));
        }
        ("give", [Value::Handle(p), Value::Bytes(b)]) => {
            let given = stacks(b)?.into_iter().filter_map(|s| s.1).collect();
            (p, InventoryOp::Give(given))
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
        (
            "set-container",
            [
                Value::Handle(w),
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::Bytes(b),
            ],
        ) => {
            return done(worlds.set_container(by, *w, [*x, *y, *z], Some(stacks(b)?)));
        }
        (
            "clear-container",
            [Value::Handle(w), Value::S32(x), Value::S32(y), Value::S32(z)],
        ) => {
            return done(worlds.set_container(by, *w, [*x, *y, *z], None));
        }
        _ => return Err(bad(function)),
    };
    done(worlds.inventory_op(by, *player, op))
}

fn answer(worlds: &Worlds, function: &str, args: &[Value]) -> Result<Value, ContractError> {
    let mut out = Vec::new();
    match (function, args) {
        ("player", [Value::Handle(p)]) => {
            let carried = worlds.carried(*p).map_err(failed)?;
            pack(&mut out, carried.slots.iter().map(|(i, s)| (*i, s)));
        }
        ("selected", [Value::Handle(p)]) => {
            return Ok(Value::U8(worlds.carried(*p).map_err(failed)?.selected));
        }
        ("container", [Value::Handle(w), Value::S32(x), Value::S32(y), Value::S32(z)]) => {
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
