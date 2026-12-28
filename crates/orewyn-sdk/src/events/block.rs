//! The events of what blocks do by themselves
//! ([ADR-0209](../../../../docs/adr/ADR-0209-block-events-and-fluid-ticks.md)). A cancel stops that
//! one change. A change whose event a plugin watches applies one tick later.

use super::Raised;
use super::decl::event;
use super::player::MOVE_FIELDS;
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

        event! {
            $event => $name, MOVE_FIELDS;
        }
    )*

        /// The typed event of a block change, by the name of its event.
        pub(super) fn block(event: &str, c: &pe::BlockChange) -> Option<Raised> {
            let from = BlockPos::new(c.from.x, c.from.y, c.from.z);
            let to = BlockPos::new(c.to.x, c.to.y, c.to.z);
            let state = BlockState(c.state);
            Some(match event {
                $($name => Raised::$event($event { from, to, state }),)*
                _ => return None,
            })
        }
    };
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
