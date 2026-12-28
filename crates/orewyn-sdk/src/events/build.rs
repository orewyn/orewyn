//! `orewyn:player/break-block` and `place-block`
//! ([ADR-0358](../../../../docs/adr/ADR-0358-break-and-place-events-hold-the-act-back.md)).

use super::decl::{CANCEL, NUMBER, event, set_ops, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::Raised;
use super::decisions::FieldDef;
use super::drops::{Droppable, Experienced};
use crate::BlockPos;
use crate::blocks::BlockState;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// One block that a break or a place changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockUpdate {
    /// Where.
    pub block: BlockPos,
    /// The state that it has.
    pub from: BlockState,
    /// The state that it gets.
    pub to: BlockState,
}

/// Items of one kind that a broken block drops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDrop {
    /// The item's ID, such as `minecraft:cobblestone`.
    pub item: String,
    /// How many.
    pub count: u32,
}

impl BlockDrop {
    /// So many of an item.
    pub fn new(item: impl Into<String>, count: u32) -> Self {
        Self {
            item: item.into(),
            count,
        }
    }
}

/// `orewyn:player/break-block`: a player is about to break a block. A cancel keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerBreakBlock {
    /// The player.
    pub player: PlayerHandle,
    /// The block that the player dug.
    pub block: BlockPos,
    /// Every block that breaks, the dug one first: a door or a bed has both halves.
    pub updates: Vec<BlockUpdate>,
    /// The ID of the held item, if the hand is not empty.
    pub tool: Option<String>,
    /// What the blocks drop. None in creative mode.
    pub drops: Vec<BlockDrop>,
    /// The experience points that the blocks give, which drop as orbs.
    pub experience: u32,
}

/// `orewyn:player/place-block`: a player is about to place a block. A cancel keeps the blocks
/// and the item as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerPlaceBlock {
    /// The player.
    pub player: PlayerHandle,
    /// The block that the player clicked.
    pub against: BlockPos,
    /// Every block that is placed: a door or a bed has both halves.
    pub updates: Vec<BlockUpdate>,
    /// The ID of the held item.
    pub item: String,
}

/// The fields of `orewyn:player/break-block`.
pub const BREAK_FIELDS: &[FieldDef] = &[CANCEL, set_ops("drops"), value("experience", NUMBER)];

/// The fields of `orewyn:player/place-block`.
pub const PLACE_FIELDS: &[FieldDef] = &[CANCEL];

event! {
    PlayerBreakBlock => "orewyn:player/break-block", BREAK_FIELDS;
    PlayerPlaceBlock => "orewyn:player/place-block", PLACE_FIELDS;
}

impl Droppable for PlayerBreakBlock {}
impl Experienced for PlayerBreakBlock {}

pub(super) fn updates(u: Vec<pe::BlockUpdate>) -> Vec<BlockUpdate> {
    u.into_iter()
        .map(|u| BlockUpdate {
            block: [u.block.x, u.block.y, u.block.z].into(),
            from: BlockState(u.from),
            to: BlockState(u.to),
        })
        .collect()
}

pub(super) fn drops(d: Vec<pe::BlockDrop>) -> Vec<BlockDrop> {
    d.into_iter()
        .map(|d| BlockDrop::new(d.item, d.count))
        .collect()
}

pub(super) fn break_block(r: pe::BreakRequest) -> Raised {
    Raised::PlayerBreakBlock(PlayerBreakBlock {
        player: PlayerHandle::from_wit(r.player),
        block: [r.block.x, r.block.y, r.block.z].into(),
        updates: updates(r.updates),
        tool: r.tool,
        drops: drops(r.drops),
        experience: r.experience,
    })
}

pub(super) fn place_block(r: pe::PlaceRequest) -> Raised {
    Raised::PlayerPlaceBlock(PlayerPlaceBlock {
        player: PlayerHandle::from_wit(r.player),
        against: [r.against.x, r.against.y, r.against.z].into(),
        updates: updates(r.updates),
        item: r.item,
    })
}
