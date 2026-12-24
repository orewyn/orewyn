//! The events of what blocks do by themselves
//! ([ADR 0510](../../../../docs/adr/0510-block-events-and-fluid-ticks.md)). A cancel stops that
//! one change. A change whose event a plugin watches applies one tick later.

use super::decisions::{Cancellable, FieldDef};
use super::player::MOVE_FIELDS;
use super::{Event, Raised};
use crate::blocks::BlockState;
use crate::world::orewyn::player::events as pe;

macro_rules! block_events {
    ($($(#[$doc:meta])* $event:ident => $name:literal),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $event {
            /// The block that causes the change.
            pub from: [i32; 3],
            /// The first block that changes.
            pub to: [i32; 3],
            /// The state that `to` gets.
            pub state: BlockState,
        }

        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        // The same one `cancel` field as a move.
        impl Cancellable for $event {
            const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
        }
    )*};
}

block_events!(
    /// `orewyn:block/flow`: a fluid moves into a block.
    BlockFlow => "orewyn:block/flow",
    /// `orewyn:block/spread`: a block spreads to another, such as fire or grass.
    BlockSpread => "orewyn:block/spread",
    /// `orewyn:block/grow`: a block grows, such as a crop or a tree.
    BlockGrow => "orewyn:block/grow",
    /// `orewyn:block/explode`: an explosion takes the block at `to`; `from` is the block of
    /// its center and `state` is air.
    BlockExplode => "orewyn:block/explode",
);

/// The typed event of a block change, by the name of its event.
pub(super) fn block(event: &str, c: &pe::BlockChange) -> Option<Raised> {
    let from = [c.from.x, c.from.y, c.from.z];
    let to = [c.to.x, c.to.y, c.to.z];
    let state = BlockState(c.state);
    Some(match event {
        BlockFlow::NAME => Raised::BlockFlow(BlockFlow { from, to, state }),
        BlockSpread::NAME => Raised::BlockSpread(BlockSpread { from, to, state }),
        BlockGrow::NAME => Raised::BlockGrow(BlockGrow { from, to, state }),
        BlockExplode::NAME => Raised::BlockExplode(BlockExplode { from, to, state }),
        _ => return None,
    })
}
