//! `orewyn:player/use-bucket` and `ignite`
//! ([ADR-0426](../../../../docs/adr/ADR-0426-bucket-and-ignite-events.md)).

use super::decl::{CANCEL, TEXT, event, value};
use alloc::string::String;
use alloc::vec::Vec;

use super::build::{self, BlockUpdate, PLACE_FIELDS};
use super::decisions::{FieldDef, Op};
use super::interaction::BlockFace;
use super::{Decisions, Raised, Value};
use crate::blocks::ItemCost;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;
use crate::{BlockPos, Vec3};

/// `orewyn:player/use-bucket`: a player is about to fill or empty a bucket. A cancel keeps
/// the blocks and the bucket as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerUseBucket {
    /// The player.
    pub player: PlayerHandle,
    /// The block that changes.
    pub block: BlockPos,
    /// Every block that changes.
    pub updates: Vec<BlockUpdate>,
    /// The ID of the held bucket.
    pub item: String,
}

/// `orewyn:player/ignite`: a player is about to light a fire, a campfire, a candle or TNT. A
/// cancel keeps the blocks and the item as they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerIgnite {
    /// The player.
    pub player: PlayerHandle,
    /// The block that changes.
    pub block: BlockPos,
    /// Every block that changes.
    pub updates: Vec<BlockUpdate>,
    /// The ID of the held item.
    pub item: String,
}

/// `orewyn:player/use-item-on-block`: a player is about to use the item in its main hand on a
/// block. It comes after the block's own use, and only when that use took nothing or the player
/// sneaks. A cancel stops what the core does with the item, such as placing it.
/// [`Decisions::take`] takes the use instead.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerUseItemOnBlock {
    /// The player.
    pub player: PlayerHandle,
    /// The clicked block.
    pub block: BlockPos,
    /// The clicked face.
    pub face: BlockFace,
    /// Where on the block, from its lowest corner.
    pub cursor: Vec3,
    /// The ID of the held item.
    pub item: String,
    /// The ID of the clicked block.
    pub block_id: String,
}

event! {
    PlayerUseItemOnBlock => "orewyn:player/use-item-on-block", ITEM_ON_BLOCK_FIELDS;
}

/// The fields of `orewyn:player/use-item-on-block`.
pub const ITEM_ON_BLOCK_FIELDS: &[FieldDef] = &[CANCEL, value("cost", TEXT)];

impl Decisions<PlayerUseItemOnBlock> {
    /// Takes the use: the core does nothing with the item, takes `cost` from it, counts it
    /// as used and raises the `item_used_on_block` advancement trigger. Creative mode pays
    /// nothing, and Unbreaking and `orewyn:player/damage-item` apply.
    #[must_use]
    pub fn take(self, cost: ItemCost) -> Self {
        let cost = match cost {
            ItemCost::Keep => "keep".into(),
            ItemCost::UseOne => "use-one".into(),
            ItemCost::Damage(by) => alloc::format!("damage {by}"),
            ItemCost::Becomes(item) => alloc::format!("becomes {item}"),
        };
        self.add_op(ITEM_ON_BLOCK_FIELDS, "cost", Op::Set(Value::Str(cost)))
    }
}

pub(super) fn use_item_on_block(r: pe::ItemOnBlockRequest) -> Raised {
    Raised::PlayerUseItemOnBlock(PlayerUseItemOnBlock {
        player: PlayerHandle::from_wit(r.player),
        block: BlockPos::new(r.block.x, r.block.y, r.block.z),
        face: r.face,
        cursor: [r.cursor.x, r.cursor.y, r.cursor.z].into(),
        item: r.item,
        block_id: r.block_id,
    })
}

macro_rules! use_event {
    ($event:ident, $name:literal, $raised:ident) => {
        event! {
            $event => $name, PLACE_FIELDS;
        }

        pub(super) fn $raised(r: pe::UseRequest) -> Raised {
            Raised::$event($event {
                player: PlayerHandle::from_wit(r.player),
                block: BlockPos::new(r.block.x, r.block.y, r.block.z),
                updates: build::updates(r.updates),
                item: r.item,
            })
        }
    };
}

use_event!(PlayerUseBucket, "orewyn:player/use-bucket", use_bucket);
use_event!(PlayerIgnite, "orewyn:player/ignite", ignite);
