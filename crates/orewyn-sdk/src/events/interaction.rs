//! The events of what a client does with its hands and channels
//! ([ADR-0098](../../../../docs/adr/ADR-0098-interaction-and-payload-events.md)).
//! A cancelled dig or use changes nothing, and the client gets the true blocks back.

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Cancellable, FieldDef};
use super::player::MOVE_FIELDS;
use super::{Event, Raised};
use crate::handles::PlayerHandle;
pub use crate::world::orewyn::player::events::{BlockFace, ClickMode, DigStage, Hand};
use crate::{BlockPos, Rotation, Vec3};

/// `orewyn:player/swing`: the client swung its arm at nothing. A dig or a use
/// has its own event and no swing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSwing {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The ID of the item in the main hand.
    pub item: Option<String>,
}

/// `orewyn:player/dig`: one step of digging a block.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDig {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// Start, abort or finish.
    pub stage: DigStage,
    /// The block `[x, y, z]`, as the client says: check the reach.
    pub block: BlockPos,
    /// The face that the client hits.
    pub face: BlockFace,
    /// The ID of the item in the main hand.
    pub item: Option<String>,
    /// The ID of the block.
    pub block_id: Option<String>,
    /// Where on the face the player looks, in the world.
    pub point: Option<Vec3>,
}

/// `orewyn:player/use-on-block`: the held item used on a block, which is how a
/// client places one.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerUseOnBlock {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// Which hand.
    pub hand: Hand,
    /// The clicked block `[x, y, z]`.
    pub block: BlockPos,
    /// The clicked face.
    pub face: BlockFace,
    /// Where on the block, from its lowest corner.
    pub cursor: Vec3,
    /// The client says its head is inside the block.
    pub inside: bool,
    /// The ID of the item in the clicking hand.
    pub item: Option<String>,
    /// The ID of the clicked block.
    pub block_id: Option<String>,
}

/// `orewyn:player/use-item`: the held item used in the air.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerUseItem {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// Which hand.
    pub hand: Hand,
    /// Where the client looked, `[yaw, pitch]`.
    pub rotation: Rotation,
    /// The ID of the item in the using hand.
    pub item: Option<String>,
    /// The rest of a click that raised `use-on-block` or `interact-entity`. Cancel the
    /// click on the block to stop it: its use of the item is stopped with it.
    pub after_click: bool,
}

/// `orewyn:player/held-slot`: the client selected a hotbar slot. A cancel puts it back on
/// the old one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerHeldSlot {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// 0 to 8.
    pub slot: u8,
}

/// `orewyn:player/payload`: a custom payload in play, on any channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPayload {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// `namespace:path`.
    pub channel: String,
    /// The bytes, as the client wrote them.
    pub data: Vec<u8>,
}

/// `orewyn:player/container-click`: a click on a slot of the player's inventory or of a
/// container. Cancel it and no item moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerContainerClick {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The block `[x, y, z]` of the open container. `None` for the player's own inventory.
    pub block: Option<BlockPos>,
    /// The slot of the window. -999 is outside of the window.
    pub slot: i16,
    /// The button, or what the mode makes of it.
    pub button: i8,
    /// How.
    pub mode: ClickMode,
}

macro_rules! events {
    ($($event:ident => $name:literal),* $(,)?) => {$(
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }
    )*};
}

events!(
    PlayerSwing => "orewyn:player/swing",
    PlayerDig => "orewyn:player/dig",
    PlayerUseOnBlock => "orewyn:player/use-on-block",
    PlayerContainerClick => "orewyn:player/container-click",
    PlayerUseItem => "orewyn:player/use-item",
    PlayerHeldSlot => "orewyn:player/held-slot",
    PlayerPayload => "orewyn:player/payload",
);

// The same one `cancel` field as a move.
impl Cancellable for PlayerSwing {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerHeldSlot {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerDig {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerUseItem {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerUseOnBlock {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

impl Cancellable for PlayerContainerClick {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}
