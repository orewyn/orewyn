//! `orewyn:player/use-bucket` and `ignite`
//! ([ADR-0426](../../../../docs/adr/ADR-0426-bucket-and-ignite-events.md)).

use alloc::string::String;
use alloc::vec::Vec;

use super::build::{self, BlockUpdate, PLACE_FIELDS};
use super::decisions::{Cancellable, FieldDef};
use super::{Event, Raised};
use crate::BlockPos;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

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

macro_rules! use_event {
    ($event:ident, $name:literal, $raised:ident) => {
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
            const FIELDS: &'static [FieldDef] = PLACE_FIELDS;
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
