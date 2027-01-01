//! The hooks of the plugin's own blocks, run inside a change, in vanilla's order.

use super::level::Level;
use super::{BlockState, Side};
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;
use orewyn_shared::world::packed;

/// What happens to a block of the plugin's own while one of its changes is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reaction {
    /// As `#[orewyn::neighbour_changed]`.
    NeighbourChanged {
        /// The block that is told.
        at: BlockPos,
        /// The default state of the block that changed.
        source: BlockState,
    },
    /// As `#[orewyn::shape_changed]`.
    ShapeChanged {
        /// The block that takes its shape.
        at: BlockPos,
        /// Where the change is, seen from `at`.
        side: Side,
    },
    /// As `#[orewyn::placed]`.
    Placed {
        /// The block that was set.
        at: BlockPos,
        /// What was there.
        old: BlockState,
    },
    /// As `#[orewyn::removed]`.
    Removed {
        /// Where the block was.
        at: BlockPos,
        /// The block that is gone.
        old: BlockState,
    },
}

/// What runs the hooks of the plugin's own blocks inside a change of [`Level::in_order`].
pub trait React {
    /// Does what the hook of `reaction` does. A change in it that goes through
    /// [`Level::in_order`] is over, its hooks included, before it returns.
    fn react(&mut self, level: &mut Level<'_>, reaction: Reaction);
}

impl Level<'_> {
    /// Makes one change as a vanilla block does, such as one [`Level::set`]. The hooks of the
    /// plugin's own claimed blocks run in `on`, where vanilla's would. They run before this
    /// returns. A change without it leaves them until after the running hook. Only the first
    /// change that `change` makes is held.
    ///
    /// ```ignore
    /// level.in_order(self, |level| level.set(at, powered))?;
    /// // Each neighbour of the plugin's has heard of it by now.
    /// level.schedule(at, 2, 0)?;
    /// ```
    ///
    /// # Errors
    ///
    /// What `change` gives, another world than the call's, or 512 changes inside one another.
    pub fn in_order<T>(
        &mut self,
        on: &mut impl React,
        change: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<T, Error> {
        host::hold_reactions(self.world.to_wit())?;
        let done = change(self);
        loop {
            let step = host::next_reaction(self.world.to_wit())?;
            self.stale(step.outdated);
            let Some(next) = step.next else {
                return done;
            };
            let at = packed::block_at(next.at);
            let state = BlockState(next.data);
            let reaction = match next.kind {
                host::ReactionKind::NeighbourChanged => {
                    Reaction::NeighbourChanged { at, source: state }
                }
                host::ReactionKind::ShapeChanged => {
                    let side = usize::try_from(next.data)
                        .ok()
                        .and_then(|s| Side::ALL.get(s).copied());
                    let side = side.unwrap_or(Side::Down);
                    Reaction::ShapeChanged { at, side }
                }
                host::ReactionKind::Placed => Reaction::Placed { at, old: state },
                host::ReactionKind::Removed => Reaction::Removed { at, old: state },
            };
            on.react(self, reaction);
        }
    }
}
