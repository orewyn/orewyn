//! The events of a player's changes, from the kernel's types to the bindings.

use crate::kernel::events::wire::{Change, ChangeCall, ModeCause, TeleportCause};
use crate::model::GameMode;

use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

fn mode(mode: GameMode) -> pe::GameModeKind {
    match mode {
        GameMode::Survival => pe::GameModeKind::Survival,
        GameMode::Creative => pe::GameModeKind::Creative,
        GameMode::Adventure => pe::GameModeKind::Adventure,
        GameMode::Spectator => pe::GameModeKind::Spectator,
    }
}

pub(super) fn change_to_wit(call: &ChangeCall) -> wit::Body {
    let change = match &call.change {
        Change::Input(k) => pe::PlayerChange::Input(pe::HeldKeys {
            forward: k.forward,
            backward: k.backward,
            left: k.left,
            right: k.right,
            jump: k.jump,
            sneak: k.sneak,
            sprint: k.sprint,
        }),
        Change::Sneak(on) => pe::PlayerChange::Sneak(*on),
        Change::Sprint(on) => pe::PlayerChange::Sprint(*on),
        Change::Glide(on) => pe::PlayerChange::Glide(*on),
        Change::Flight(on) => pe::PlayerChange::Flight(*on),
        Change::Jump => pe::PlayerChange::Jump,
        Change::Mount(on) => pe::PlayerChange::Mount(super::ride::ride(on)),
        Change::Dismount(from, why) => {
            pe::PlayerChange::Dismount(super::ride::dismount(from, *why))
        }
        Change::SpectateStart(target) => pe::PlayerChange::SpectateStart(target.to_string()),
        Change::SpectateEnd(target, why) => {
            pe::PlayerChange::SpectateEnd(super::spectate::end(*target, *why))
        }
        Change::Settings => pe::PlayerChange::Settings,
        Change::Push { velocity, adds } => {
            let [x, y, z] = *velocity;
            pe::PlayerChange::Push(pe::PlayerPush {
                velocity: (x, y, z),
                adds: *adds,
            })
        }
        Change::Teleport(to) => {
            let [x, y, z] = to.position;
            let [yaw, pitch] = to.rotation;
            pe::PlayerChange::Teleport(pe::TeleportChange {
                world: to.world.clone(),
                position: pe::Position { x, y, z },
                rotation: pe::Rotation { yaw, pitch },
                cause: match to.cause {
                    TeleportCause::Command => pe::TeleportCause::Command,
                    TeleportCause::Plugin => pe::TeleportCause::Plugin,
                    TeleportCause::EnderPearl => pe::TeleportCause::EnderPearl,
                    TeleportCause::SpectatorMenu => pe::TeleportCause::SpectatorMenu,
                },
            })
        }
        Change::GameMode {
            from, to, cause, ..
        } => pe::PlayerChange::GameMode(pe::GameModeChange {
            from: mode(*from),
            to: mode(*to),
            cause: match cause {
                ModeCause::Command => pe::GameModeCause::Command,
                ModeCause::Plugin => pe::GameModeCause::Plugin,
                ModeCause::World => pe::GameModeCause::World,
            },
        }),
    };
    wit::Body::Change(pe::ChangeRequest {
        player: handle_to_wit(call.player),
        change,
    })
}
