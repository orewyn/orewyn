//! The sound calls of `host:display`.

use crate::kernel::{Sender, SoundOrigin, Worlds};
use crate::model::{MAX_SOUND_NAME, NamedSound, SoundCategory, is_sound_name};
use crate::plugin::contracts::{ContractError, Handle, Value};

use super::failed;

/// The loudest volume and the highest pitch, in thousandths.
const MAX_VOLUME: u32 = 1_000_000;
const MAX_PITCH: u32 = 2000;

fn name(sound: &str) -> Result<String, ContractError> {
    if sound.len() > MAX_SOUND_NAME {
        let n = sound.len();
        return Err(failed(format!(
            "a sound name has at most {MAX_SOUND_NAME} bytes, not {n}"
        )));
    }
    if !is_sound_name(sound) {
        return Err(failed(format!("`{sound}` is not a sound name")));
    }
    Ok(sound.to_owned())
}

fn category(name: &str) -> Result<SoundCategory, ContractError> {
    SoundCategory::from_name(name).ok_or_else(|| failed(format!("no sound category `{name}`")))
}

#[allow(clippy::cast_precision_loss, reason = "at most 1000000")]
fn thousandths(what: &str, v: u32, max: u32) -> Result<f32, ContractError> {
    if v > max {
        return Err(failed(format!("a {what} is at most {max}, not {v}")));
    }
    Ok(v as f32 / 1000.0)
}

fn finite(at: [f64; 3]) -> Result<[f64; 3], ContractError> {
    if !at.iter().all(|v| v.is_finite()) {
        return Err(failed("a sound plays from a finite place"));
    }
    Ok(at)
}

pub(crate) fn place(at: [f64; 3]) -> Result<SoundOrigin, ContractError> {
    Ok(SoundOrigin::Place(finite(at)?))
}

/// The arguments that the three calls to play share: name, category, volume, pitch, seed.
pub(crate) fn named(
    sound: &str,
    kind: &str,
    volume: u32,
    pitch: u32,
    seed: i64,
) -> Result<NamedSound, ContractError> {
    Ok(NamedSound {
        name: name(sound)?,
        category: category(kind)?,
        volume: thousandths("volume", volume, MAX_VOLUME)?,
        pitch: thousandths("pitch", pitch, MAX_PITCH)?,
        seed,
    })
}

/// Answers a sound call, or `None` if `function` is no sound call.
pub(super) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Option<Result<(), ContractError>> {
    let play = |origin, sound| worlds.play_sound(by, player, origin, sound).map_err(failed);
    Some(match (function, rest) {
        (
            "player-sound",
            [
                Value::Handle(source),
                Value::Str(sound),
                Value::Str(kind),
                Value::U32(volume),
                Value::U32(pitch),
                Value::S64(seed),
            ],
        ) => named(sound, kind, *volume, *pitch, *seed)
            .and_then(|s| play(SoundOrigin::Player(*source), s)),
        (
            "npc-sound",
            [
                Value::U32(npc),
                Value::Str(sound),
                Value::Str(kind),
                Value::U32(volume),
                Value::U32(pitch),
                Value::S64(seed),
            ],
        ) => {
            named(sound, kind, *volume, *pitch, *seed).and_then(|s| play(SoundOrigin::Npc(*npc), s))
        }
        ("stop-sound", [Value::Str(sound), Value::Str(kind)]) => {
            stop(worlds, by, player, sound, kind)
        }
        _ => return None,
    })
}

/// `world-sound` and `world-sound-except`: a sound for every player near the place, but
/// `except`.
pub(crate) fn at_world(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    at: [f64; 3],
    sound: NamedSound,
    except: Option<Handle>,
) -> Result<(), ContractError> {
    finite(at)?;
    worlds
        .play_world_sound(by, world, at, sound, except)
        .map_err(failed)
}

fn stop(
    worlds: &Worlds,
    by: &Sender<'_>,
    player: Handle,
    sound: &str,
    kind: &str,
) -> Result<(), ContractError> {
    let sound = (!sound.is_empty()).then(|| name(sound)).transpose()?;
    let kind = (!kind.is_empty()).then(|| category(kind)).transpose()?;
    worlds.stop_sound(by, player, sound, kind).map_err(failed)
}
