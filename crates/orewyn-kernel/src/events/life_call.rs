//! What the events of death and respawn carry.

use orewyn_contracts::contracts::Handle;

/// The state of a dying player or mob.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Doomed {
    /// Whether the last damage bypasses invulnerability, such as the void.
    pub bypasses_invulnerability: bool,
    /// The item ID in its main hand.
    pub main_hand: Option<String>,
    /// The item ID in its off hand.
    pub off_hand: Option<String>,
}

/// What a death or respawn event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifeCall {
    /// `orewyn:player/death`: a player has no health left.
    Death {
        /// Who dies.
        player: Handle,
        /// The player who dealt the last blow.
        killer: Option<Handle>,
        /// The damage type, such as `minecraft:fall`.
        kind: String,
        /// What the world's `keep_inventory` game rule says.
        keep_inventory: bool,
        /// What a plugin can know to save the player.
        doomed: Doomed,
    },
    /// `orewyn:player/respawn`: a dead player asked to come back.
    Respawn {
        /// Who comes back.
        player: Handle,
        /// The world that it comes back in unless a plugin sets another.
        to: String,
    },
}

impl LifeCall {
    pub(crate) fn player(&self) -> Handle {
        match self {
            Self::Death { player, .. } | Self::Respawn { player, .. } => *player,
        }
    }
}
