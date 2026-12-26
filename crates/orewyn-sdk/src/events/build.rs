//! `orewyn:player/break-block` and `place-block`
//! ([ADR i0511](../../../../docs/adr/i0511-break-and-place-events-hold-the-act-back.md)).

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Cancellable, FieldDef, Kind, Leaves, Rule, decide_fn};
use super::{Decisions, Event, Raised, Value};
use crate::blocks::BlockState;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// One block that a break or a place changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockUpdate {
    /// Where.
    pub block: [i32; 3],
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

// The element of the `drops` field, as the host reads it.
fn element(d: &BlockDrop) -> String {
    format!("{} {}", d.item, d.count)
}

/// `orewyn:player/break-block`: a player is about to break a block. A cancel keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerBreakBlock {
    /// The player.
    pub player: PlayerHandle,
    /// The block that the player dug.
    pub block: [i32; 3],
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
    pub against: [i32; 3],
    /// Every block that is placed: a door or a bed has both halves.
    pub updates: Vec<BlockUpdate>,
    /// The ID of the held item.
    pub item: String,
}

/// The fields of `orewyn:player/break-block`.
pub const BREAK_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "drops",
        rule: Rule::SetOps,
        kinds: &[Kind::Add, Kind::Remove],
    },
    FieldDef {
        field: "experience",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set, Kind::Modify],
    },
];

/// The fields of `orewyn:player/place-block`.
pub const PLACE_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

macro_rules! build_event {
    ($event:ident, $name:literal, $fields:ident) => {
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        impl Cancellable for $event {
            const FIELDS: &'static [FieldDef] = $fields;
        }
    };
}

pub(super) use build_event;

build_event!(PlayerBreakBlock, "orewyn:player/break-block", BREAK_FIELDS);
build_event!(PlayerPlaceBlock, "orewyn:player/place-block", PLACE_FIELDS);

impl Leaves for PlayerBreakBlock {}

impl<E: Leaves> Decisions<E> {
    decide_fn!(
        /// Drops these items too. An item that is dropped already is one entry with the
        /// event's count, so add a different count, or remove that entry first.
        add_drop, E::FIELDS, "drops", value Add(BlockDrop) => |d| Value::Str(element(&d)));
    decide_fn!(
        /// Does not drop one of the event's entries, given as the event has it.
        remove_drop, E::FIELDS, "drops", value Remove(BlockDrop) => |d| Value::Str(element(&d)));
    decide_fn!(
        /// Leaves this many experience points.
        set_experience, E::FIELDS, "experience", value Set(u32) => |p| Value::Int(i64::from(p)));
}

pub(super) fn updates(u: Vec<pe::BlockUpdate>) -> Vec<BlockUpdate> {
    u.into_iter()
        .map(|u| BlockUpdate {
            block: [u.block.x, u.block.y, u.block.z],
            from: BlockState(u.from),
            to: BlockState(u.to),
        })
        .collect()
}

pub(super) fn break_block(r: pe::BreakRequest) -> Raised {
    Raised::PlayerBreakBlock(PlayerBreakBlock {
        player: PlayerHandle::from_wit(r.player),
        block: [r.block.x, r.block.y, r.block.z],
        updates: updates(r.updates),
        tool: r.tool,
        drops: r
            .drops
            .into_iter()
            .map(|d| BlockDrop::new(d.item, d.count))
            .collect(),
        experience: r.experience,
    })
}

pub(super) fn place_block(r: pe::PlaceRequest) -> Raised {
    Raised::PlayerPlaceBlock(PlayerPlaceBlock {
        player: PlayerHandle::from_wit(r.player),
        against: [r.against.x, r.against.y, r.against.z],
        updates: updates(r.updates),
        item: r.item,
    })
}
