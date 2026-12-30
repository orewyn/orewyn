//! What a plugin does when a projectile hits a block that it claims.
//! `#[orewyn::handlers]` writes this trait next to [`Handlers`](super::Handlers).

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// The projectile hook of a plugin. Its method has a default that does nothing.
pub trait StrikeHandlers {
    /// A projectile hit a claimed block (`#[orewyn::struck]`, claim `projectile-hit`). The
    /// core does nothing of its own to the block: ring, light, chime and signal it here, and
    /// return what only the core can do.
    #[cfg(orewyn_blocks)]
    fn struck(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _strike: &crate::blocks::Strike,
    ) -> crate::blocks::StrikeOutcome {
        crate::blocks::StrikeOutcome::Nothing
    }
}
