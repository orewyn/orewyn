//! The client of a player.

use crate::kernel::ClientOp;
use crate::model::Abilities;
use wasmtime::component::{ComponentType, Lift, Lower};

use super::players::ask;
use super::{Id, Import, handle, rest};
use crate::plugin::host::host_api::failed;

#[allow(clippy::struct_excessive_bools, reason = "the fields of a WIT record")]
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct AbilitiesRow {
    invulnerable: bool,
    flying: bool,
    #[component(name = "may-fly")]
    may_fly: bool,
    instabuild: bool,
    #[component(name = "fly-speed")]
    fly_speed: f32,
    #[component(name = "walk-speed")]
    walk_speed: f32,
}

#[allow(clippy::struct_excessive_bools, reason = "the fields of a WIT record")]
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct StanceRow {
    sneaking: bool,
    sprinting: bool,
    swimming: bool,
    gliding: bool,
    #[component(name = "using-item")]
    using_item: bool,
}

#[expect(clippy::struct_excessive_bools, reason = "the fields of a WIT record")]
#[derive(ComponentType, Lift, Lower)]
#[component(record)]
struct KeysRow {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    jump: bool,
    sneak: bool,
    sprint: bool,
}

/// `host:clients/read` `held-keys`.
fn held_keys(import: Import<'_, '_>) -> wasmtime::Result<()> {
    import.answer(|call, (p,): (Id,)| {
        let (worlds, _) = call.by();
        worlds
            .with_client(handle(p), |row| {
                let k = row.keys;
                KeysRow {
                    forward: k.forward,
                    backward: k.backward,
                    left: k.left,
                    right: k.right,
                    jump: k.jump,
                    sneak: k.sneak,
                    sprint: k.sprint,
                }
            })
            .map_err(failed)
    })
}

/// The numbers of `host:clients/read` and `manage`.
pub(super) fn client(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "abilities" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let a = row.abilities;
                    AbilitiesRow {
                        invulnerable: a.invulnerable,
                        flying: a.flying,
                        may_fly: a.may_fly,
                        instabuild: a.instabuild,
                        fly_speed: a.fly_speed,
                        walk_speed: a.walk_speed,
                    }
                })
                .map_err(failed)
        }),
        "held-keys" => held_keys(import),
        "stance" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let s = row.stance;
                    StanceRow {
                        sneaking: s.sneaking,
                        sprinting: s.sprinting,
                        swimming: s.swimming,
                        gliding: s.gliding,
                        using_item: s.hand.is_some(),
                    }
                })
                .map_err(failed)
        }),
        "rotation" => import.answer(|call, (p,): (Id,)| {
            let (worlds, _) = call.by();
            worlds
                .with_client(handle(p), |row| {
                    let [yaw, pitch] = row.rotation;
                    (yaw, pitch)
                })
                .map_err(failed)
        }),
        "teleport" => import.answer(
            |call, (p, x, y, z, yaw, pitch): (Id, f64, f64, f64, f32, f32)| {
                let to = ClientOp::Teleport {
                    position: [x, y, z],
                    rotation: [yaw, pitch],
                };
                ask(call, p, to)
            },
        ),
        "set-abilities" => import.answer(
            |call,
             (p, invulnerable, flying, may_fly, instabuild, fly_speed, walk_speed): (
                Id,
                bool,
                bool,
                bool,
                bool,
                f32,
                f32,
            )| {
                if !fly_speed.is_finite() || !walk_speed.is_finite() {
                    return Err(failed("a speed is a finite number"));
                }
                let abilities = Abilities {
                    invulnerable,
                    flying,
                    may_fly,
                    instabuild,
                    fly_speed,
                    walk_speed,
                };
                ask(call, p, ClientOp::Abilities(abilities))
            },
        ),
        _ => return rest::players(import),
    })
}
