//! `host:entities/any`: acts on a player or an entity that a plugin names by UUID.

use uuid::Uuid;

use crate::kernel::{Act, Sender, Worlds};
use crate::model::{BodyChange, EquipmentSlot};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_players;

/// The slots of `equip`, in the order of their numbers.
const SLOTS: [EquipmentSlot; 6] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];

/// Answers the calls that take no floats; the UUID is the first argument.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let [Value::Str(uuid), rest @ ..] = args else {
        return Err(bad(function));
    };
    let act = match (function, rest) {
        ("remove", []) => Act::Remove,
        ("kill", []) => Act::Kill,
        (
            "add-effect",
            [
                Value::Str(name),
                Value::U32(amplifier),
                Value::S32(duration),
                Value::Bool(particles),
            ],
        ) => Act::Body(host_players::add_effect(
            name, *amplifier, *duration, *particles,
        )?),
        ("remove-effect", [Value::Str(name)]) => {
            Act::Body(BodyChange::RemoveEffect(host_players::effect(name)?))
        }
        ("clear-effects", []) => Act::Body(BodyChange::ClearEffects),
        ("reset-attribute", [Value::Str(name)]) => {
            let name = host_players::attribute(name)?.name;
            Act::Body(BodyChange::Attribute(name, None))
        }
        ("equip", [Value::Bytes(items)]) => equip(worlds, items)?,
        _ => return Err(bad(function)),
    };
    ask(worlds, by, uuid, None, act).map(|()| Value::Unit)
}

/// Asks for `act` on whoever has `uuid`; a place goes to the world of `to`.
pub(crate) fn ask(
    worlds: &Worlds,
    by: &Sender<'_>,
    uuid: &str,
    to: Option<Handle>,
    act: Act,
) -> Result<(), ContractError> {
    let uuid = self::uuid(uuid)?;
    worlds.act_on(by, uuid, to, act).map_err(failed)
}

pub(crate) fn uuid(text: &str) -> Result<Uuid, ContractError> {
    Uuid::parse_str(text).map_err(|_| failed(format!("`{text}` is not a UUID")))
}

fn equip(worlds: &Worlds, items: &[u8]) -> Result<Act, ContractError> {
    let slots = super::placed::entries(worlds, items, 6)?;
    let slots = slots
        .into_iter()
        .filter_map(|(slot, stack)| Some((*SLOTS.get(usize::from(slot))?, stack)));
    Ok(Act::Equip(slots.collect()))
}
