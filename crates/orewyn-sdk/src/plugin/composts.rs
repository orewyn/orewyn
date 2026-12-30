//! What a plugin does when a container feeds a composter that it claims.
//! `#[orewyn::handlers]` writes this trait next to [`Handlers`](super::Handlers).

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// The composter hook of a plugin. Its method has a default that does nothing.
pub trait CompostHandlers {
    /// A hopper, a dropper or a plugin puts one `item` into the claimed composter at `at`
    /// (`#[orewyn::composted]`, claim `compost`). Return true if it went in, which uses it up,
    /// and set the block yourself. The core's rule is not asked.
    #[cfg(orewyn_blocks)]
    fn composted(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _item: &str,
    ) -> bool {
        false
    }
}
