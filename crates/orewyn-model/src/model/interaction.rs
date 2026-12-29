//! What a client does with its hands and channels: swing, dig, use, the held
//! slot and custom payloads
//! ([ADR-0098](../../../docs/adr/ADR-0098-interaction-and-payload-events.md)).

use serde::{Deserialize, Serialize};

use super::EquipmentSlot;

/// Which hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hand {
    /// The main hand.
    Main,
    /// The off hand.
    Off,
}

/// How an arm moves in a swing, as the `swing_animation` of an item names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwingKind {
    /// The arm does not move.
    None,
    /// The swing of a hit.
    Whack,
    /// The thrust of a spear.
    Stab,
}

/// A swing of an arm. The default is that of an item that names none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SwingAnimation {
    /// How the arm moves.
    pub kind: SwingKind,
    /// How long it takes, in ticks.
    pub ticks: u32,
}

impl Default for SwingAnimation {
    fn default() -> Self {
        Self {
            kind: SwingKind::Whack,
            ticks: 6,
        }
    }
}

impl Hand {
    /// The place on the body where this hand holds its item.
    #[must_use]
    pub const fn slot(self) -> EquipmentSlot {
        match self {
            Self::Main => EquipmentSlot::MainHand,
            Self::Off => EquipmentSlot::OffHand,
        }
    }
}

/// A face of a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs, reason = "the names are the faces")]
pub enum Face {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

/// How far a dig is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DigStage {
    /// The client hits the block. In creative mode it is broken at once.
    Start,
    /// The client stopped before the block broke.
    Abort,
    /// The client says the block broke.
    Finish,
}

/// One step of digging a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Dig {
    /// How far.
    pub stage: DigStage,
    /// The block `[x, y, z]`.
    pub block: [i32; 3],
    /// The face that the client hits.
    pub face: Face,
    /// The client's block change sequence number, which the instance acknowledges.
    pub sequence: i32,
}

/// The held item used on a block, which is how a client places one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct UseOnBlock {
    /// Which hand.
    pub hand: Hand,
    /// The block `[x, y, z]` that was clicked. A placed block would go
    /// against its `face`.
    pub block: [i32; 3],
    /// The clicked face.
    pub face: Face,
    /// Where on the block, from its lowest corner.
    pub cursor: [f32; 3],
    /// The client says its head is inside the block.
    pub inside: bool,
    /// The client's block change sequence number, which the instance acknowledges.
    pub sequence: i32,
}

/// The held item used in the air.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct UseItem {
    /// Which hand.
    pub hand: Hand,
    /// Where the client looked, `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// The client's number for the change that it predicts; the kernel acknowledges it.
    pub sequence: i32,
}

/// A custom payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Payload {
    /// `namespace:path`.
    pub channel: String,
    /// At most 32767 bytes, as the client wrote them.
    pub data: Vec<u8>,
}
