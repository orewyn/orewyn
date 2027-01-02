//! What the events of a player's changes carry.

use crate::model::{Abilities, DismountReason, GameMode, HeldKeys, Ride, SpectateEndReason};
use orewyn_contracts::contracts::Handle;
use uuid::Uuid;

/// Who asks for a teleport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
pub enum ModeCause {
    /// The `gamemode` command.
    Command,
    /// A plugin.
    Plugin,
    /// The world that the player enters sets it.
    World,
}

/// Where a teleport goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Teleport {
    /// The world that the player arrives in.
    pub world: String,
    /// `[x, y, z]`.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Who asks.
    pub cause: TeleportCause,
    /// Whether it takes the player to `world`; otherwise it moves them within the world they
    /// are in.
    pub(crate) moves: bool,
    /// Whether such a move spares the client the loading screen.
    pub(crate) seamless: bool,
}

/// What a player changed, or is about to.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Holds other movement keys.
    Input(HeldKeys),
    /// Sneaks or not.
    Sneak(bool),
    /// Sprints or not.
    Sprint(bool),
    /// Starts to glide, or stopped.
    Glide(bool),
    /// Starts or stops flying.
    Flight(bool),
    /// Left the ground upwards.
    Jump,
    /// Got on a vehicle.
    Mount(Ride),
    /// Got off one.
    Dismount(Ride, DismountReason),
    /// Began to view through the entity with this UUID.
    SpectateStart(Uuid),
    /// Stopped viewing through it.
    SpectateEnd(Uuid, SpectateEndReason),
    /// The client sent its settings again.
    Settings,
    /// Is pushed: the server gave the player's own client a velocity.
    Push {
        /// Blocks per tick.
        velocity: [f64; 3],
        /// Whether the client adds it to its own velocity; otherwise it replaces it.
        adds: bool,
    },
    /// Is teleported.
    Teleport(Teleport),
    /// Gets another game mode.
    GameMode {
        /// The mode it has.
        from: GameMode,
        /// The mode it gets.
        to: GameMode,
        /// Who asks.
        cause: ModeCause,
        /// Abilities that were set after the mode was asked for, which follow it.
        then: Option<Abilities>,
    },
}

// Positions, rotations and speeds are finite.
impl Eq for Change {}

impl Change {
    /// The event that plugins subscribe to.
    pub(crate) const fn event(&self) -> &'static str {
        match self {
            Self::Input(_) => "orewyn:player/input",
            Self::Sneak(_) => "orewyn:player/toggle-sneak",
            Self::Sprint(_) => "orewyn:player/toggle-sprint",
            Self::Glide(_) => "orewyn:player/toggle-glide",
            Self::Flight(_) => "orewyn:player/toggle-flight",
            Self::Jump => "orewyn:player/jump",
            Self::Mount(_) => "orewyn:player/mount",
            Self::Dismount(..) => "orewyn:player/dismount",
            Self::SpectateStart(_) => "orewyn:player/spectate-start",
            Self::SpectateEnd(..) => "orewyn:player/spectate-end",
            Self::Settings => "orewyn:player/settings",
            Self::Push { .. } => "orewyn:player/push",
            Self::Teleport(_) => "orewyn:player/teleport",
            Self::GameMode { .. } => "orewyn:player/game-mode",
        }
    }

    /// Whether it has happened already, which no cancel undoes.
    pub(crate) const fn happened(&self) -> bool {
        matches!(
            self,
            Self::Input(_)
                | Self::Sneak(_)
                | Self::Sprint(_)
                | Self::Glide(false)
                | Self::Jump
                | Self::Mount(_)
                | Self::Dismount(..)
                | Self::SpectateStart(_)
                | Self::SpectateEnd(..)
                | Self::Settings
                | Self::Push { .. }
        )
    }
}

/// What a change event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeCall {
    /// Who changes.
    pub player: Handle,
    /// What changes.
    pub change: Change,
}
