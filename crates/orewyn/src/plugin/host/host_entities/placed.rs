//! `placed`, `remove-placed`, `turn-stand`, `dress-stand` and `set-frame` of `host:entities`:
//! the armour stands, item frames, paintings, cushions, carts and boats of a world, which a
//! plugin names by UUID.

use orewyn_shared::world::db;
use orewyn_shared::world::{PlacedEntity, item_stacks};
use uuid::Uuid;

use crate::kernel::{PlacedEdit, Seen, Sender, Worlds};
use crate::model::item::{ItemData, ItemStack};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;

/// The slots of a stand.
const SLOTS: u8 = 6;

/// The answer to `remove-placed`, `dress-stand` or `set-frame`, which take no floats; `None` for any other
/// function.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    function: &str,
    rest: &[Value],
) -> Option<Result<Value, ContractError>> {
    Some(match (function, rest) {
        ("remove-placed", [Value::Str(uuid)]) => {
            edit(worlds, by, world, uuid, PlacedEdit::Remove)
        }
        ("dress-stand", [Value::Str(uuid), Value::Bytes(items)]) => {
            dress(worlds, items).and_then(|change| edit(worlds, by, world, uuid, change))
        }
        ("set-frame", [Value::Str(uuid), Value::Bytes(item), Value::U8(turn)]) => {
            frame(worlds, item, *turn).and_then(|change| edit(worlds, by, world, uuid, change))
        }
        _ => return None,
    })
    .map(|done| done.map(|()| Value::Unit))
}

/// `placed`: the bytes of those within `radius` of `center`.
pub(crate) fn placed(
    worlds: &Worlds,
    world: Handle,
    center: [f64; 3],
    radius: f64,
) -> Result<Vec<u8>, ContractError> {
    if !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius < 0.0 {
        return Err(failed("the point is finite and the radius is not below 0"));
    }
    let items = worlds.item_data().unwrap_or_default();
    let found = worlds
        .within::<Seen>(world, center, radius)
        .map_err(failed)?;
    let found: Vec<PlacedEntity> = found.iter().map(|s| row(&items, s)).collect();
    Ok(db::encode(&found))
}

/// `turn-stand`.
pub(crate) fn turn(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    uuid: &str,
    rotation: [f32; 2],
) -> Result<(), ContractError> {
    if !rotation.iter().all(|v| v.is_finite()) {
        return Err(failed("the angles are finite"));
    }
    edit(worlds, by, world, uuid, PlacedEdit::Turn(rotation))
}

fn row(data: &ItemData, seen: &Seen) -> PlacedEntity {
    let read = |nbt: &[u8]| data.format.as_ref()?.read_stack(&data.table, nbt);
    let stacks: Vec<(u8, ItemStack)> = seen
        .stacks
        .iter()
        .filter(|(_, nbt)| !nbt.is_empty())
        .filter_map(|(slot, nbt)| Some((*slot, read(nbt)?)))
        .collect();
    let mut items = Vec::new();
    host_items::pack(&mut items, stacks.iter().map(|(slot, s)| (*slot, s)));
    PlacedEntity {
        uuid: seen.uuid,
        kind: seen.kind.to_owned(),
        position: seen.position,
        rotation: seen.rotation,
        turn: seen.turn,
        items,
        color: seen.color,
    }
}

fn edit(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    uuid: &str,
    change: PlacedEdit,
) -> Result<(), ContractError> {
    let uuid = Uuid::parse_str(uuid).map_err(|_| failed(format!("`{uuid}` is not a UUID")))?;
    worlds.edit_placed(by, world, uuid, change).map_err(failed)
}

/// The entries of `items`, each in a slot below `slots`.
pub(crate) fn entries(
    worlds: &Worlds,
    items: &[u8],
    slots: u8,
) -> Result<Vec<(u8, Option<ItemStack>)>, ContractError> {
    // Counted before the stacks are built, so that a long list costs nothing.
    let count = item_stacks::read(items).map(|e| e.len());
    if count.map_or(true, |n| n > usize::from(slots)) {
        return Err(failed(format!("at most {slots} items that read")));
    }
    let data = worlds.item_data().map_err(failed)?;
    let read = host_items::read(&data, items, None)?;
    if let Some((slot, _)) = read.iter().find(|(slot, _)| *slot >= slots) {
        return Err(failed(format!("there is no slot {slot}")));
    }
    Ok(read)
}

fn dress(worlds: &Worlds, items: &[u8]) -> Result<PlacedEdit, ContractError> {
    let read = entries(worlds, items, SLOTS)?;
    let slots = read.into_iter().map(|(slot, s)| (usize::from(slot), s));
    Ok(PlacedEdit::Dress(slots.collect()))
}

fn frame(worlds: &Worlds, item: &[u8], turn: u8) -> Result<PlacedEdit, ContractError> {
    let mut read = entries(worlds, item, 1)?;
    let (Some((_, stack)), true) = (read.pop(), turn < 8) else {
        return Err(failed("a frame takes one item and a turn from 0 to 7"));
    };
    // A hit frame drops what it holds, and it shows one.
    if stack.as_ref().is_some_and(|s| s.count != 1) {
        return Err(failed("a frame holds one item, not a stack"));
    }
    Ok(PlacedEdit::Frame(stack.map(Box::new), turn))
}
