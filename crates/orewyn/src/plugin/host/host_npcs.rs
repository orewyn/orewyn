//! The host contract `host:npcs`: player NPCs
//! ([ADR 0485](../../../docs/adr/0485-player-npcs.md)). What a plugin gives is
//! checked here, before it reaches a client.

use std::sync::Arc;

use crate::kernel::{Hide, NpcChange, NpcGesture, Sender, Worlds};
use crate::model::{EquipmentSlot, Equipped, Hand, Npc, NpcForm, NpcLook, NpcSkin};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::{host_hidden, host_items};

mod look;

/// The longest name that a game profile has.
const MAX_NAME: usize = 16;
/// Mojang's `textures` values are under 2 KiB and their signatures 684 bytes.
const MAX_SKIN_VALUE: usize = 8192;
const MAX_SKIN_SIGNATURE: usize = 1024;

fn name(name: &str) -> Result<String, ContractError> {
    let length = name.chars().count();
    if length == 0 || length > MAX_NAME || name.chars().any(char::is_control) {
        return Err(failed(format!(
            "an NPC name has 1 to {MAX_NAME} characters, none of them a control character"
        )));
    }
    Ok(name.to_owned())
}

fn base64(text: &str, max: usize) -> bool {
    text.len() <= max
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
}

fn skin(skin: &str) -> Result<Option<NpcSkin>, ContractError> {
    if skin.is_empty() {
        return Ok(None);
    }
    let (value, signature) = skin.split_once(' ').unwrap_or((skin, ""));
    if value.is_empty() || signature.is_empty() {
        return Err(failed("a skin has a value and a signature, or neither"));
    }
    if !base64(value, MAX_SKIN_VALUE) || !base64(signature, MAX_SKIN_SIGNATURE) {
        return Err(failed(format!(
            "a skin is base64: a value of at most {MAX_SKIN_VALUE} bytes and a signature of at most {MAX_SKIN_SIGNATURE}"
        )));
    }
    Ok(Some(NpcSkin {
        value: value.to_owned(),
        signature: signature.to_owned(),
    }))
}

/// Vanilla's limit on a horizontal coordinate, which also bounds the height here.
const MAX_COORDINATE: f64 = 3.0e7;

/// The equipment slots in the order of their numbers, vanilla's.
const SLOTS: [EquipmentSlot; 6] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];

/// What packed items put on an NPC: each entry's slot is its number in [`SLOTS`].
fn equipment(worlds: &Worlds, bytes: &[u8]) -> Result<Vec<Equipped>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let mut worn: Vec<Equipped> = Vec::new();
    for (number, stack) in host_items::read(&data, bytes, None)? {
        let slot = SLOTS.get(usize::from(number)).copied();
        let slot = slot.ok_or_else(|| failed("an equipment slot is 0 to 5"))?;
        if worn.iter().any(|(s, _)| *s == slot) {
            return Err(failed("an equipment slot is given once"));
        }
        if stack.is_some() {
            worn.push((slot, stack));
        }
    }
    // The same items in another order are no change.
    worn.sort_by_key(|(slot, _)| SLOTS.iter().position(|s| s == slot));
    Ok(worn)
}

fn gesture(animation: &str) -> Result<NpcGesture, ContractError> {
    match animation {
        "swing" => Ok(NpcGesture::Swing(Hand::Main)),
        "swing-off-hand" => Ok(NpcGesture::Swing(Hand::Off)),
        "hurt" => Ok(NpcGesture::Hurt),
        _ => Err(failed(
            "an animation is `swing`, `swing-off-hand` or `hurt`",
        )),
    }
}

/// `yaw pitch`, in degrees.
fn angles_of(text: &str) -> Result<[f32; 2], ContractError> {
    let wrong = || failed(format!("`{text}` is not `yaw pitch`"));
    let angles: Vec<f32> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|_| wrong())?;
    <[f32; 2]>::try_from(angles).map_err(|_| wrong())
}

/// Where an NPC is, `[yaw, pitch]` and whether it sneaks.
pub(crate) type Pose = ([f64; 3], [f32; 2], bool);

/// `x y z yaw pitch`, all finite, then `sneaking` when it sneaks.
pub(crate) fn pose(text: &str) -> Result<Pose, ContractError> {
    let wrong = || failed(format!("`{text}` is not `x y z yaw pitch`"));
    let (numbers, sneaking) = match text.strip_suffix(" sneaking") {
        Some(numbers) => (numbers, true),
        None => (text, false),
    };
    let n: Vec<f64> = numbers
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .map_err(|_| wrong())?;
    let [x, y, z, yaw, pitch] = n.as_slice() else {
        return Err(wrong());
    };
    if !n.iter().all(|v| v.is_finite()) || [x, y, z].iter().any(|v| v.abs() > MAX_COORDINATE) {
        return Err(wrong());
    }
    #[allow(clippy::cast_possible_truncation, reason = "an angle is an f32")]
    let rotation = [
        yaw.rem_euclid(360.0) as f32,
        pitch.clamp(-90.0, 90.0) as f32,
    ];
    Ok(([*x, *y, *z], rotation, sneaking))
}

/// Answers one call of `host:npcs/write`; the world handle is the first
/// argument of every function.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let subject = |number| Hide::Npc(world, number);
    if let Some(done) = host_hidden::numbered(worlds, by, function, rest, subject) {
        return done;
    }
    let done = match (function, rest) {
        (
            "spawn",
            [
                Value::U32(number),
                Value::Str(npc_name),
                Value::Str(at),
                Value::Str(textures),
                Value::U8(skin_parts),
            ],
        ) => {
            let (position, rotation, sneaking) = pose(at)?;
            let npc = Npc {
                position,
                rotation,
                sneaking,
                look: Arc::new(NpcLook {
                    name: name(npc_name)?,
                    skin: skin(textures)?,
                    skin_parts: *skin_parts,
                    name_shown: true,
                    viewer_skin: false,
                    form: NpcForm::default(),
                }),
                equipment: Vec::new(),
            };
            worlds.spawn_npc(by, world, *number, npc)
        }
        ("remove", [Value::U32(number)]) => worlds.remove_npc(by, world, *number),
        ("equip", [Value::U32(number), Value::Bytes(items)]) => {
            let change = NpcChange::Equip(equipment(worlds, items)?);
            worlds.change_npc(by, world, *number, change)
        }
        ("look", [Value::U32(number), Value::Str(kind), Value::Bytes(data)]) => {
            let change = NpcChange::Form(look::form(worlds, kind, data)?);
            worlds.change_npc(by, world, *number, change)
        }
        ("name-shown", [Value::U32(number), Value::Bool(shown)]) => {
            worlds.change_npc(by, world, *number, NpcChange::NameShown(*shown))
        }
        ("viewer-skin", [Value::U32(number), Value::Bool(on)]) => {
            worlds.change_npc(by, world, *number, NpcChange::ViewerSkin(*on))
        }
        ("animate", [Value::U32(number), Value::Str(animation)]) => {
            let change = NpcChange::Gesture(gesture(animation)?);
            worlds.change_npc(by, world, *number, change)
        }
        (
            "turn",
            [
                Value::U32(number),
                Value::Handle(viewer),
                Value::Str(angles),
            ],
        ) => {
            let angles = angles_of(angles)?;
            worlds.turn_npc(by, world, *number, *viewer, angles)
        }
        (f, _) => return Err(bad(f)),
    };
    done.map(|()| Value::Unit).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_client_cannot_take_is_refused() {
        assert!(name("Guide").is_ok());
        for wrong in ["", "seventeen letters", "a\nb"] {
            assert!(name(wrong).is_err(), "{wrong:?}");
        }
        assert!(skin("").is_ok_and(|s| s.is_none()));
        assert!(skin("aGk= aGk=").is_ok_and(|s| s.is_some()));
        assert!(skin("aGk=").is_err());
        assert!(skin("not base64! aGk=").is_err());
        assert!(skin(&format!("{} aGk=", "a".repeat(MAX_SKIN_VALUE + 1))).is_err());
        assert!(
            pose("1 2 3 450 100")
                .is_ok_and(|(_, r, s)| r.map(f32::to_bits) == [90_f32.to_bits(); 2] && !s)
        );
        assert!(pose("1 2 3 0 0 sneaking").is_ok_and(|(.., s)| s));
        for wrong in ["1 2 3 4", "1 2 3 4 nan", "4e7 2 3 0 0"] {
            assert!(pose(wrong).is_err(), "{wrong}");
        }
    }
}
