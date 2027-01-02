//! What a plugin can read and change about a player's client: the game mode
//! and the abilities ([ADR-0089](../../docs/adr/ADR-0089-host-clients-and-the-setback-rule.md)).
//!
//! Host contracts carry no records or floats yet, so both cross a contract
//! as `key=value` lines. `ponytail:` text instead of records. Upgrade path:
//! record and float values in `orewyn-contracts`, then a record in the WIT.

/// A game mode, by its vanilla name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameMode {
    /// `survival`.
    Survival,
    /// `creative`.
    Creative,
    /// `adventure`.
    Adventure,
    /// `spectator`: what every player joins as
    /// ([ADR-0422](../../docs/adr/ADR-0422-settings-of-the-worlds.md)).
    #[default]
    Spectator,
}

impl GameMode {
    /// The vanilla name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }

    /// The game mode with this vanilla name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [
            Self::Survival,
            Self::Creative,
            Self::Adventure,
            Self::Spectator,
        ]
        .into_iter()
        .find(|m| m.name() == name)
    }
}

/// The ability flags and speeds that the client gets in its abilities packet.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the four ability flags of the protocol"
)]
pub struct Abilities {
    /// Takes no damage.
    pub invulnerable: bool,
    /// Flies now.
    pub flying: bool,
    /// May start flying.
    pub may_fly: bool,
    /// Breaks blocks at once and places without using items.
    pub instabuild: bool,
    /// The flying speed; vanilla 0.05.
    pub fly_speed: f32,
    /// The walking speed; vanilla 0.1.
    pub walk_speed: f32,
}

impl Default for Abilities {
    /// The abilities of a spectator.
    fn default() -> Self {
        Self::of(GameMode::Spectator)
    }
}

impl Abilities {
    /// The abilities that vanilla gives a game mode.
    #[must_use]
    pub const fn of(mode: GameMode) -> Self {
        let (creative, spectator) = (
            matches!(mode, GameMode::Creative),
            matches!(mode, GameMode::Spectator),
        );
        Self {
            invulnerable: creative || spectator,
            flying: spectator,
            may_fly: creative || spectator,
            instabuild: creative,
            fly_speed: 0.05,
            walk_speed: 0.1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_modes_parse_by_their_vanilla_names() {
        assert_eq!(GameMode::parse("creative"), Some(GameMode::Creative));
        assert_eq!(GameMode::parse("god"), None);
        assert_ne!(
            Abilities::of(GameMode::Survival),
            Abilities::of(GameMode::Creative)
        );
    }
}

/// Why a spectator stopped viewing through an entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectateEndReason {
    /// The spectator sneaked.
    Sneak,
    /// The spectator was teleported, or moved to another world.
    Teleport,
    /// The spectator left spectator mode.
    GameMode,
    /// The target left the world of the spectator, or is hidden from it now.
    TargetLeft,
    /// A command or a plugin gave the spectator its own view back.
    Stopped,
    /// The spectator views through another target now.
    Switched,
}
