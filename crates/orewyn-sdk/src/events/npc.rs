//! `orewyn:player/npc-click`.

use alloc::string::String;

use super::{Event, Hand, Raised};
use crate::handles::PlayerHandle;

/// `orewyn:player/npc-click`: a hit or a use of an NPC. React to it. A use comes
/// once for each hand that the client tries, the main hand first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerNpcClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the plugin that spawned the NPC: compare it with your own.
    pub plugin: String,
    /// The plugin's number for the NPC, in the player's world.
    pub npc: u32,
    /// The hand; a hit is with the main hand.
    pub hand: Hand,
    /// Whether it was a hit, not a use.
    pub attack: bool,
}

impl Event for PlayerNpcClick {
    const NAME: &'static str = "orewyn:player/npc-click";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerNpcClick(p) => Some(p),
            _ => None,
        }
    }
}
