//! The events of a container screen beside its clicks: open, craft, drag and close.

use super::decl::event;
use alloc::string::String;
use alloc::vec::Vec;

use super::player::MOVE_FIELDS;
use crate::BlockPos;
use crate::handles::PlayerHandle;

/// `orewyn:player/container-open`: a block's screen is about to open. Cancel it and it stays
/// shut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerContainerOpen {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The block.
    pub block: BlockPos,
}

/// `orewyn:player/container-craft`: a click is about to take what a crafting grid, a
/// stonecutter or a cartography table made. Cancel it and nothing is used up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerContainerCraft {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The block of the open container. `None` for the player's own inventory.
    pub block: Option<BlockPos>,
    /// The item that is made, such as `minecraft:chest`.
    pub item: String,
    /// How many one craft makes.
    pub count: u8,
    /// Whether the player takes as many as fit, with shift.
    pub all: bool,
}

/// `orewyn:player/container-drag`: a drag is about to put items in several slots. Cancel it
/// and no item moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerContainerDrag {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The window, 0 for the player's own inventory.
    pub window: i32,
    /// The block of the open container. `None` for the player's own inventory.
    pub block: Option<BlockPos>,
    /// The slots of the window that were dragged over, in order.
    pub slots: Vec<i16>,
}

/// `orewyn:player/container-close`: a container's screen closed. It cannot be cancelled, and
/// a player who leaves the instance raises none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerContainerClose {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The window.
    pub window: i32,
    /// The block.
    pub block: BlockPos,
}

event! {
    PlayerContainerOpen => "orewyn:player/container-open", MOVE_FIELDS;
    PlayerContainerCraft => "orewyn:player/container-craft", MOVE_FIELDS;
    PlayerContainerDrag => "orewyn:player/container-drag", MOVE_FIELDS;
    PlayerContainerClose => "orewyn:player/container-close";
}

// The same one `cancel` field as a move.
