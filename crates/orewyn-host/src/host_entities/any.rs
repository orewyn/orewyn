//! `host:entities/any`: acts on a player or an entity that a plugin names by UUID, seats it, and
//! reads its tags, attributes and seating.

use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::{Act, LONGEST_TAG, LeashAct, Sender, Worlds, is_tag_word};
use crate::model::{AttributesRead, BodyChange, EquipmentSlot, Hand, SwingAnimation, SwingKind};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_players;

/// The slots of `equip`, in the order of their numbers.
const SLOTS: [EquipmentSlot; 8] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
    EquipmentSlot::Body,
    EquipmentSlot::Saddle,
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
        ("tags", []) => return tags(worlds, uuid),
        ("riding", []) => {
            let text = worlds.seating_text(self::uuid(uuid)?).map_err(failed)?;
            return Ok(Value::Str(text));
        }
        ("add-tag", [Value::Str(name)]) => tag(name, true)?,
        ("remove-tag", [Value::Str(name)]) => tag(name, false)?,
        ("leash", [Value::Str(holder), Value::Str(by)]) => Act::Leash(LeashAct::Tie {
            holder: Some(self::uuid(holder)?),
            by: player(by)?,
        }),
        ("unleash", [Value::Str(by)]) => Act::Leash(LeashAct::Tie {
            holder: None,
            by: player(by)?,
        }),
        ("mount", [Value::Str(vehicle)]) => Act::Mount(self::uuid(vehicle)?),
        ("dismount", []) => Act::Dismount,
        ("swing", [Value::Bool(off), Value::Str(animation), Value::U32(ticks)]) => {
            swing(*off, animation, *ticks)?
        }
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
        ("remove-attribute-modifier", [Value::Str(name), Value::Str(id)]) => {
            Act::Body(host_players::remove_modifier(name, id)?)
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

/// The attributes of who has `uuid`, as the last tick left them.
pub(crate) fn attributes(
    worlds: &Worlds,
    uuid: &str,
) -> Result<Arc<AttributesRead>, ContractError> {
    worlds.named_attributes(self::uuid(uuid)?).map_err(failed)
}

pub(crate) fn uuid(text: &str) -> Result<Uuid, ContractError> {
    Uuid::parse_str(text).map_err(|_| failed(format!("`{text}` is not a UUID")))
}

/// The player of `by`, which is empty for none.
fn player(by: &str) -> Result<Option<Uuid>, ContractError> {
    (!by.is_empty()).then(|| uuid(by)).transpose()
}

fn swing(off: bool, animation: &str, ticks: u32) -> Result<Act, ContractError> {
    let kind = match animation {
        "none" => SwingKind::None,
        "whack" => SwingKind::Whack,
        "stab" => SwingKind::Stab,
        _ => return Err(failed("a swing animation is `none`, `whack` or `stab`")),
    };
    if ticks == 0 || i32::try_from(ticks).is_err() {
        return Err(failed("a swing takes 1 to 2147483647 ticks"));
    }
    let hand = if off { Hand::Off } else { Hand::Main };
    let animation = SwingAnimation { kind, ticks };
    Ok(Act::Swing { hand, animation })
}

fn tag(tag: &str, add: bool) -> Result<Act, ContractError> {
    if tag.is_empty() || tag.len() > LONGEST_TAG || !is_tag_word(tag) {
        let why = "a tag is one word of letters, digits, `_`, `-`, `.` and `+`";
        return Err(failed(format!("{why}, at most {LONGEST_TAG} bytes")));
    }
    let tag = tag.to_owned();
    Ok(Act::Tag { tag, add })
}

/// The tags as `tags` lays them out.
fn tags(worlds: &Worlds, uuid: &str) -> Result<Value, ContractError> {
    let tags = worlds.named_tags(self::uuid(uuid)?).map_err(failed)?;
    let mut out = Vec::new();
    for tag in tags {
        let length =
            u32::try_from(tag.len()).map_err(|_| failed("a tag is too long".to_owned()))?;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(tag.as_bytes());
    }
    Ok(Value::Bytes(out))
}

fn equip(worlds: &Worlds, items: &[u8]) -> Result<Act, ContractError> {
    let slots = super::placed::entries(worlds, items, 8)?;
    let slots = slots
        .into_iter()
        .filter_map(|(slot, stack)| Some((*SLOTS.get(usize::from(slot))?, stack)));
    Ok(Act::Equip(slots.collect()))
}
