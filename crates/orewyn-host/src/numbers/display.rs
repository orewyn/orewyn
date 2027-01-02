//! What one player sees or hears at a place.

use crate::kernel::{ClientOp, Sender, Worlds};
use crate::model::PlayerCommand;
use crate::plugin::contracts::ContractError;

use super::{Call, Id, Import, handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_display::{environment, particles, sound, tilt};

fn show(call: &Call<'_>, player: Id, command: PlayerCommand) -> Result<(), ContractError> {
    let (worlds, by): (&Worlds, Sender<'_>) = call.by();
    worlds
        .client_op(&by, handle(player), ClientOp::Show(command))
        .map_err(failed)
}

pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Particle = (Id, String, f64, f64, f64, f64, f64, f64, u32);
    type Burst = (Id, Vec<u8>, f32, f32, f32, f32, u32);
    type Sound = (Id, String, String, f64, f64, f64, u32, u32, i64);
    type SoundExcept = (Id, String, String, f64, f64, f64, u32, u32, i64, Id);
    Some(match import.function {
        "hurt-tilt" => {
            import.answer(|call, (p, direction): (Id, f32)| show(call, p, tilt(direction)?))
        }
        "particle" => import.answer(|call, (p, name, x, y, z, dx, dy, dz, count): Particle| {
            let command = particles::particle(&name, [x, y, z], [dx, dy, dz], count)?;
            show(call, p, command)
        }),
        "particle-burst" => import.answer(|call, (p, kind, dx, dy, dz, speed, count): Burst| {
            let (worlds, _) = call.by();
            let command = particles::burst(worlds, &kind, [dx, dy, dz], speed, count)?;
            show(call, p, command)
        }),
        "sound" => import.answer(
            |call, (p, name, category, x, y, z, volume, pitch, seed): Sound| {
                let (worlds, by) = call.by();
                let at = sound::place([x, y, z])?;
                let named = sound::named(&name, &category, volume, pitch, seed)?;
                worlds.play_sound(&by, handle(p), at, named).map_err(failed)
            },
        ),
        "world-sound" => import.answer(
            |call, (w, name, category, x, y, z, volume, pitch, seed): Sound| {
                let (worlds, by) = call.by();
                let named = sound::named(&name, &category, volume, pitch, seed)?;
                sound::at_world(worlds, &by, handle(w), [x, y, z], named, None)
            },
        ),
        "world-sound-except" => import.answer(
            |call, (w, name, category, x, y, z, volume, pitch, seed, except): SoundExcept| {
                let (worlds, by) = call.by();
                let named = sound::named(&name, &category, volume, pitch, seed)?;
                let except = Some(handle(except));
                sound::at_world(worlds, &by, handle(w), [x, y, z], named, except)
            },
        ),
        "player-border" => {
            import.answer(|call, (p, x, z, size, warning): (Id, f64, f64, f64, u32)| {
                let change = environment::border(x, z, size, warning)?;
                show(call, p, PlayerCommand::Environment(change))
            })
        }
        _ => return None,
    })
}
