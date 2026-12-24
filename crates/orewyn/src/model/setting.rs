//! The names and values of the settings that can change while the instance
//! runs; [`LiveSettings`](crate::model::LiveSettings) holds them.

use serde::{Deserialize, Serialize};

use crate::model::GameMode;

/// Declares [`Setting`] and [`SettingName`] with the same variants.
macro_rules! settings {
    ($($(#[$doc:meta])* $name:ident($type:ty),)+) => {
        /// One setting with its value.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum Setting {
            $($(#[$doc])* $name($type),)+
        }

        /// Which setting a caller asks for.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum SettingName {
            $($(#[$doc])* $name,)+
        }

        impl Setting {
            /// Which setting this is.
            #[must_use]
            pub const fn name(&self) -> SettingName {
                match self {
                    $(Self::$name(_) => SettingName::$name,)+
                }
            }
        }

        impl SettingName {
            /// Every setting.
            pub const ALL: &[Self] = &[$(Self::$name,)+];
        }
    };
}

settings! {
    /// The server list message.
    Motd(String),
    /// The most players at once.
    MaxPlayers(u32),
    /// Whether only the whitelist and operators may join.
    UseAllowlist(bool),
    /// Whether players that arrive by a transfer are accepted.
    AcceptTransfers(bool),
    /// The chunks around a player that the client sees.
    ViewDistance(u32),
    /// Whether a player taken off the whitelist is kicked at once.
    EnforceAllowlist(bool),
    /// Whether server list pings are answered.
    StatusReplies(bool),
    /// Whether the server list names no players.
    HideOnlinePlayers(bool),
    /// The minutes without an action after which a player is kicked; 0 never.
    PlayerIdleTimeout(u32),
    /// The level that `op` gives.
    OperatorUserPermissionLevel(u32),
    /// The seconds without a player after which the worlds stand still; 0 never.
    PauseWhenEmptySeconds(u32),
    /// The blocks around the spawn point that only operators change; 0 none.
    SpawnProtectionRadius(u32),
    /// Whether a player who floats may stay.
    AllowFlight(bool),
    /// The mode of a new player in a world that sets none.
    GameMode(GameMode),
    /// Whether each join gives the mode, and not only the first.
    ForceGameMode(bool),
    /// The tracking ranges of entities, in percent of vanilla's.
    EntityBroadcastRange(u32),
    /// The chunks around a player that tick.
    SimulationDistance(u32),
    /// Whether the worlds are saved between ticks.
    Autosave(bool),
}
