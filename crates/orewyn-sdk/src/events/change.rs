//! What a player changes: held keys, sneaking, sprinting, gliding, flying, jumping, the hands, the
//! client's settings, teleports and game mode
//! ([ADR-0360](../../../../docs/adr/ADR-0360-player-change-events.md)).

mod spectate;
pub use spectate::{PlayerSpectateEnd, PlayerSpectateStart, SpectateEndReason};

use super::decl::event;
use alloc::string::String;

use super::Raised;
use super::player::MOVE_FIELDS;
use crate::clients::{GameMode, HeldKeys};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;
use crate::{Rotation, Vec3};

/// Who asks for a teleport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TeleportCause {
    /// The `teleport` command.
    Command,
    /// A plugin.
    Plugin,
    /// A thrown ender pearl.
    EnderPearl,
    /// The teleport menu of a spectator.
    SpectatorMenu,
}

/// Who changes a game mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GameModeCause {
    /// The `gamemode` command.
    Command,
    /// A plugin.
    Plugin,
    /// The world that the player enters sets it.
    World,
}

/// `orewyn:player/input`: a player pressed or released a movement key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInput {
    /// The player.
    pub player: PlayerHandle,
    /// The keys that the player holds now.
    pub keys: HeldKeys,
}

/// `orewyn:player/toggle-sneak`: a player started or stopped sneaking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerToggleSneak {
    /// The player.
    pub player: PlayerHandle,
    /// Whether the player sneaks now.
    pub sneaking: bool,
}

/// `orewyn:player/toggle-sprint`: a player started or stopped sprinting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerToggleSprint {
    /// The player.
    pub player: PlayerHandle,
    /// Whether the player sprints now.
    pub sprinting: bool,
}

/// `orewyn:player/toggle-glide`: a player is about to glide with an elytra, or has landed. A cancel
/// keeps a player from gliding. It does nothing to a landing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerToggleGlide {
    /// The player.
    pub player: PlayerHandle,
    /// `true` to start, `false` for a glide that ended.
    pub gliding: bool,
}

/// `orewyn:player/toggle-flight`: a player is about to start or stop flying. A cancel keeps
/// what the player did before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerToggleFlight {
    /// The player.
    pub player: PlayerHandle,
    /// Whether the player is about to fly.
    pub flying: bool,
}

/// `orewyn:player/jump`: a player left the ground upwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerJump {
    /// The player.
    pub player: PlayerHandle,
}

/// `orewyn:player/settings`: the client sent other settings. Read them with
/// `ctx.client_info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSettings {
    /// The player.
    pub player: PlayerHandle,
}

/// `orewyn:player/push`: the instance gave the client of a player a velocity. Causes are knockback,
/// an explosion, the pull of a fishing rod and a launch by a plugin. The event comes before any
/// move that it can explain.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerPush {
    /// The player.
    pub player: PlayerHandle,
    /// In blocks per tick.
    pub velocity: Vec3,
    /// Whether the client adds it to its own velocity. If not, it replaces that velocity.
    pub adds: bool,
}

/// `orewyn:player/swap-hands`: a player is about to trade the items of its two hands. A
/// cancel leaves them where they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSwapHands {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
}

/// `orewyn:player/teleport`: a player is about to be teleported. A cancel keeps them.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerTeleport {
    /// The player.
    pub player: PlayerHandle,
    /// The ID of the world that the player arrives in.
    pub world: String,
    /// Where the player arrives.
    pub position: Vec3,
    /// Where it looks.
    pub rotation: Rotation,
    /// Who asks.
    pub cause: TeleportCause,
}

/// `orewyn:player/game-mode`: a player is about to get another game mode. A cancel keeps the
/// old one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerGameMode {
    /// The player.
    pub player: PlayerHandle,
    /// The mode that the player has.
    pub from: GameMode,
    /// The mode that the player gets.
    pub to: GameMode,
    /// Who asks.
    pub cause: GameModeCause,
}

event! {
    PlayerInput => "orewyn:player/input";
    PlayerToggleSneak => "orewyn:player/toggle-sneak";
    PlayerToggleSprint => "orewyn:player/toggle-sprint";
    PlayerToggleGlide => "orewyn:player/toggle-glide", MOVE_FIELDS;
    PlayerToggleFlight => "orewyn:player/toggle-flight", MOVE_FIELDS;
    PlayerJump => "orewyn:player/jump";
    PlayerSettings => "orewyn:player/settings";
    PlayerPush => "orewyn:player/push";
    PlayerSwapHands => "orewyn:player/swap-hands", MOVE_FIELDS;
    PlayerTeleport => "orewyn:player/teleport", MOVE_FIELDS;
    PlayerGameMode => "orewyn:player/game-mode", MOVE_FIELDS;
}

fn mode(mode: pe::GameModeKind) -> GameMode {
    match mode {
        pe::GameModeKind::Survival => GameMode::Survival,
        pe::GameModeKind::Creative => GameMode::Creative,
        pe::GameModeKind::Adventure => GameMode::Adventure,
        pe::GameModeKind::Spectator => GameMode::Spectator,
    }
}

/// The typed event of a change.
pub(super) fn change(r: pe::ChangeRequest) -> Raised {
    let player = PlayerHandle::from_wit(r.player);
    match r.change {
        pe::PlayerChange::Input(k) => Raised::PlayerInput(PlayerInput {
            player,
            keys: HeldKeys {
                forward: k.forward,
                backward: k.backward,
                left: k.left,
                right: k.right,
                jump: k.jump,
                sneak: k.sneak,
                sprint: k.sprint,
            },
        }),
        pe::PlayerChange::Sneak(sneaking) => {
            Raised::PlayerToggleSneak(PlayerToggleSneak { player, sneaking })
        }
        pe::PlayerChange::Sprint(sprinting) => {
            Raised::PlayerToggleSprint(PlayerToggleSprint { player, sprinting })
        }
        pe::PlayerChange::Glide(gliding) => {
            Raised::PlayerToggleGlide(PlayerToggleGlide { player, gliding })
        }
        pe::PlayerChange::Flight(flying) => {
            Raised::PlayerToggleFlight(PlayerToggleFlight { player, flying })
        }
        pe::PlayerChange::Jump => Raised::PlayerJump(PlayerJump { player }),
        pe::PlayerChange::Mount(on) => super::ride::mount(player, on),
        pe::PlayerChange::Dismount(d) => super::ride::dismount(player, d),
        pe::PlayerChange::SpectateStart(target) => spectate::start(player, &target),
        pe::PlayerChange::SpectateEnd(end) => spectate::end(player, &end),
        pe::PlayerChange::Settings => Raised::PlayerSettings(PlayerSettings { player }),
        pe::PlayerChange::Push(p) => Raised::PlayerPush(PlayerPush {
            player,
            velocity: <[f64; 3]>::from(p.velocity).into(),
            adds: p.adds,
        }),
        pe::PlayerChange::Teleport(t) => Raised::PlayerTeleport(PlayerTeleport {
            player,
            world: t.world,
            position: [t.position.x, t.position.y, t.position.z].into(),
            rotation: [t.rotation.yaw, t.rotation.pitch].into(),
            cause: match t.cause {
                pe::TeleportCause::Command => TeleportCause::Command,
                pe::TeleportCause::Plugin => TeleportCause::Plugin,
                pe::TeleportCause::EnderPearl => TeleportCause::EnderPearl,
                pe::TeleportCause::SpectatorMenu => TeleportCause::SpectatorMenu,
            },
        }),
        pe::PlayerChange::GameMode(g) => Raised::PlayerGameMode(PlayerGameMode {
            player,
            from: mode(g.from),
            to: mode(g.to),
            cause: match g.cause {
                pe::GameModeCause::Command => GameModeCause::Command,
                pe::GameModeCause::Plugin => GameModeCause::Plugin,
                pe::GameModeCause::World => GameModeCause::World,
            },
        }),
    }
}
