//! The host contract `host:npcs`: player NPCs
//! ([ADR-0206](../../../docs/adr/ADR-0206-player-npcs.md)). What a plugin gives is
//! checked here, before it reaches a client.

use std::sync::Arc;

use crate::kernel::{Hide, NpcChange, NpcGesture, Sender, Worlds};
use crate::model::item::GEAR_SLOTS;
use crate::model::{Equipped, Hand, Npc, NpcForm, NpcLook, SignedSkin};
use crate::plugin::contracts::{ContractError, Handle, Value};

use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::{host_hidden, host_items};

pub(crate) mod look;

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

fn skin(skin: &str) -> Result<Option<SignedSkin>, ContractError> {
    if skin.is_empty() {
        return Ok(None);
    }
    signed_skin(skin).map(Some)
}

/// A skin as its value, a space and its signature.
pub(crate) fn signed_skin(skin: &str) -> Result<SignedSkin, ContractError> {
    let (value, signature) = skin.split_once(' ').unwrap_or((skin, ""));
    if value.is_empty() || signature.is_empty() {
        return Err(failed("a skin has a value and a signature, or neither"));
    }
    if !base64(value, MAX_SKIN_VALUE) || !base64(signature, MAX_SKIN_SIGNATURE) {
        return Err(failed(format!(
            "a skin is base64: a value of at most {MAX_SKIN_VALUE} bytes and a signature of at most {MAX_SKIN_SIGNATURE}"
        )));
    }
    Ok(SignedSkin {
        value: value.to_owned(),
        signature: signature.to_owned(),
    })
}

/// Vanilla's limit on a horizontal coordinate, which also bounds the height here.
const MAX_COORDINATE: f64 = 3.0e7;

/// What packed items put on an NPC: each entry's slot is its number in [`GEAR_SLOTS`].
fn equipment(worlds: &Worlds, bytes: &[u8]) -> Result<Vec<Equipped>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let mut worn: Vec<Equipped> = Vec::new();
    for (number, stack) in host_items::read(&data, bytes, None)? {
        let slot = GEAR_SLOTS.get(usize::from(number)).copied();
        let slot = slot.ok_or_else(|| failed("an equipment slot is 0 to 5"))?;
        if worn.iter().any(|(s, _)| *s == slot) {
            return Err(failed("an equipment slot is given once"));
        }
        if stack.is_some() {
            worn.push((slot, stack));
        }
    }
    // The same items in another order are no change.
    worn.sort_by_key(|(slot, _)| GEAR_SLOTS.iter().position(|s| s == slot));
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

/// Where an entity stands and looks: a finite position within vanilla's bounds, the yaw
/// turned into one turn and the pitch held between straight up and down.
pub(crate) fn pose(
    position: [f64; 3],
    [yaw, pitch]: [f32; 2],
) -> Result<([f64; 3], [f32; 2]), ContractError> {
    let [x, y, z] = position;
    if !position
        .iter()
        .all(|v| v.is_finite() && v.abs() <= MAX_COORDINATE)
        || !yaw.is_finite()
        || !pitch.is_finite()
    {
        return Err(failed(format!(
            "`{x} {y} {z} {yaw} {pitch}` is not `x y z yaw pitch`"
        )));
    }
    Ok((position, [yaw.rem_euclid(360.0), pitch.clamp(-90.0, 90.0)]))
}

/// The NPC that `spawn` asks for.
pub(crate) fn npc(
    npc_name: &str,
    position: [f64; 3],
    rotation: [f32; 2],
    sneaking: bool,
    textures: &str,
    skin_parts: u8,
) -> Result<Npc, ContractError> {
    let (position, rotation) = pose(position, rotation)?;
    Ok(Npc {
        position,
        rotation,
        sneaking,
        look: Arc::new(NpcLook {
            name: name(npc_name)?,
            skin: skin(textures)?,
            skin_parts,
            name_shown: true,
            viewer_skin: false,
            form: NpcForm::default(),
        }),
        equipment: Vec::new(),
    })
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
            pose([1.0, 2.0, 3.0], [450.0, 100.0])
                .is_ok_and(|(_, r)| { r.map(f32::to_bits) == [90_f32.to_bits(); 2] })
        );
        for (at, turn) in [
            ([4.0e7, 2.0, 3.0], [0.0, 0.0]),
            ([1.0, 2.0, 3.0], [f32::NAN, 0.0]),
        ] {
            assert!(pose(at, turn).is_err(), "{at:?} {turn:?}");
        }
    }
}
