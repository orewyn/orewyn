//! Why a block changes.

use alloc::vec::Vec;

use orewyn_shared::world::packed;

use super::level::words_of;
use super::{BlockState, Level};
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;

/// Why a block changes: the `orewyn:block/*` event that [`Level::change`](Level::change) raises.
// closed: the causes are those of the WIT `cause` of `host:blocks/level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// `orewyn:block/grow`.
    Grow,
    /// `orewyn:block/spread`.
    Spread,
    /// `orewyn:block/burn`: TNT that burns is primed.
    Burn,
    /// `orewyn:block/ignite`.
    Ignite,
    /// `orewyn:block/fade`.
    Fade,
    /// `orewyn:block/form`.
    Form,
    /// `orewyn:block/decay`: the blocks go with their drops, whatever state is given.
    Decay,
}

impl Cause {
    pub(super) const fn to_wit(self) -> host::Cause {
        match self {
            Self::Grow => host::Cause::Grow,
            Self::Spread => host::Cause::Spread,
            Self::Burn => host::Cause::Burn,
            Self::Ignite => host::Cause::Ignite,
            Self::Fade => host::Cause::Fade,
            Self::Form => host::Cause::Form,
            Self::Decay => host::Cause::Decay,
        }
    }
}

impl Level<'_> {
    /// Changes blocks for a cause, as the core's own rules do. It raises the
    /// `orewyn:block/*` event of the cause, which a plugin can cancel. The event names the
    /// block at `from` and the first of `blocks`.
    ///
    /// True if the blocks are set now. False while a plugin watches the event. Then they are
    /// set in the next tick, unless that plugin cancels them.
    ///
    /// ```ignore
    /// #[orewyn::random_tick]
    /// fn grow(&mut self, _ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos) {
    ///     let _ = level.change(Cause::Grow, at, &[(at, self.ripe)]);
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// No block, where no chunk is loaded, a state that does not exist, or more than 32,768
    /// blocks in one call.
    pub fn change(
        &mut self,
        cause: Cause,
        from: BlockPos,
        blocks: &[(BlockPos, BlockState)],
    ) -> Result<bool, Error> {
        let list: Vec<(u64, u32)> = blocks
            .iter()
            .map(|&(at, state)| (packed::block(words_of(at)), state.0))
            .collect();
        let from = packed::block(words_of(from));
        let done = host::change(self.world.to_wit(), from, cause.to_wit(), &list)?;
        let applied = done.is_some();
        self.stale(done.unwrap_or_default());
        Ok(applied)
    }
}
