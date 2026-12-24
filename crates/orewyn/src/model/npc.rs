//! A player NPC: a player entity that no client controls
//! ([ADR 0485](../../../docs/adr/0485-player-npcs.md)).

use std::sync::Arc;

/// A signed `textures` property of a game profile. A client shows the skin of
/// another player only with a signature that Mojang made.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NpcSkin {
    /// The property value, in base64.
    pub value: String,
    /// Its signature, in base64.
    pub signature: String,
}

/// What an NPC looks like. A change of it spawns the NPC again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NpcLook {
    /// The name above its head.
    pub name: String,
    /// Its skin; `None` gives a default skin.
    pub skin: Option<NpcSkin>,
    /// The bits of the visible skin layers.
    pub skin_parts: u8,
}

/// An NPC in a world.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Npc {
    /// Where its feet are.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether it sneaks.
    pub sneaking: bool,
    /// What it looks like; shared with every client that sees it.
    pub look: Arc<NpcLook>,
}
