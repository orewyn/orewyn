//! What a client is told about the other players: the tab list, and the
//! players in view ([ADR 0200](../../docs/adr/0200-player-visibility-and-game-modes.md)).

use std::sync::Arc;

use uuid::Uuid;

use crate::client::GameMode;
use crate::npc::NpcLook;

/// What a player is doing with its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent bits of the client's state"
)]
pub struct Stance {
    /// Holds the sneak key.
    pub sneaking: bool,
    /// Sprints.
    pub sprinting: bool,
    /// Sprints in water.
    pub swimming: bool,
    /// Glides with an elytra.
    pub gliding: bool,
}

impl Stance {
    /// The stance as `key=value` lines.
    #[must_use]
    pub fn to_text(self) -> String {
        format!(
            "sneaking={}\nsprinting={}\nswimming={}\ngliding={}",
            self.sneaking, self.sprinting, self.swimming, self.gliding
        )
    }
}

/// One change of what a client knows about another player. Players are named
/// by UUID; the edge knows their profiles and entity IDs.
#[derive(Debug, Clone, PartialEq)]
pub enum Tracked {
    /// Add the player to the tab list, or change its game mode there.
    List {
        /// Who.
        uuid: Uuid,
        /// Its game mode.
        mode: GameMode,
    },
    /// Take the player off the tab list.
    Unlist(Uuid),
    /// The player came into view.
    Spawn {
        /// Who.
        uuid: Uuid,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// What it does.
        stance: Stance,
    },
    /// An NPC came into view. It moves, changes its stance and leaves view as
    /// a player does; it is never in the tab list.
    SpawnNpc {
        /// Which NPC.
        uuid: Uuid,
        /// What it looks like.
        look: Arc<NpcLook>,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// What it does.
        stance: Stance,
    },
    /// A falling block came into view. The client moves it by itself; it leaves view as a
    /// player does.
    SpawnFalling {
        /// Which one.
        uuid: Uuid,
        /// The block state that it shows.
        state: u32,
        /// Where it is.
        position: [f64; 3],
        /// Blocks per tick.
        velocity: [f64; 3],
    },
    /// A player in view moved or turned.
    Move {
        /// Who.
        uuid: Uuid,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// A player in view changed what it does, or the instance corrects what
    /// this client's own player does.
    Stance {
        /// Who.
        uuid: Uuid,
        /// What it does now.
        stance: Stance,
    },
    /// The player left view.
    Despawn(Uuid),
}
