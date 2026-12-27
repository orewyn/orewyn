//! The events of what blocks do by themselves
//! ([ADR-0209](../../../../docs/adr/ADR-0209-block-events-and-fluid-ticks.md)). A cancel stops that
//! one change. A change whose event a plugin watches applies one tick later.

use super::decisions::{Cancellable, FieldDef};
use super::player::MOVE_FIELDS;
use super::{Event, Raised};
use crate::BlockPos;
use crate::blocks::BlockState;
use crate::world::orewyn::player::events as pe;

macro_rules! block_events {
    ($($(#[$doc:meta])* $event:ident => $name:literal),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $event {
            /// The block that causes the change.
            pub from: BlockPos,
            /// The first block that changes.
            pub to: BlockPos,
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
    /// `orewyn:block/explode`: an explosion takes the block at `to`. `from` is the block of its
    /// center and `state` is air.
    BlockExplode => "orewyn:block/explode",
    /// `orewyn:block/burn`: fire burns the block at `to` away, or takes its place.
    BlockBurn => "orewyn:block/burn",
    /// `orewyn:block/ignite`: a new fire appears in the air at `to`, from fire, lava or an
    /// explosion.
    BlockIgnite => "orewyn:block/ignite",
    /// `orewyn:block/fade`: a block melts, dies or dries, such as ice, coral or farmland.
    BlockFade => "orewyn:block/fade",
    /// `orewyn:block/form`: lava or concrete powder sets into a solid block, water freezes or
    /// snow settles.
    BlockForm => "orewyn:block/form",
    /// `orewyn:block/decay`: leaves decay away from logs.
    BlockDecay => "orewyn:block/decay",
    /// `orewyn:block/piston`: the piston at `from` moves. `to` is the farthest block along its
    /// facing that the move fills or takes a block from, and `state` is the piston's.
    BlockPiston => "orewyn:block/piston",
);

/// The typed event of a block change, by the name of its event.
pub(super) fn block(event: &str, c: &pe::BlockChange) -> Option<Raised> {
    let from = [c.from.x, c.from.y, c.from.z];
    let to = [c.to.x, c.to.y, c.to.z];
    let state = BlockState(c.state);
    Some(match event {
        BlockFlow::NAME => Raised::BlockFlow(BlockFlow {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockSpread::NAME => Raised::BlockSpread(BlockSpread {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockGrow::NAME => Raised::BlockGrow(BlockGrow {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockExplode::NAME => Raised::BlockExplode(BlockExplode {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockBurn::NAME => Raised::BlockBurn(BlockBurn {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockIgnite::NAME => Raised::BlockIgnite(BlockIgnite {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockFade::NAME => Raised::BlockFade(BlockFade {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockForm::NAME => Raised::BlockForm(BlockForm {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockDecay::NAME => Raised::BlockDecay(BlockDecay {
            from: from.into(),
            to: to.into(),
            state,
        }),
        BlockPiston::NAME => Raised::BlockPiston(BlockPiston {
            from: from.into(),
            to: to.into(),
            state,
        }),
        _ => return None,
    })
}
