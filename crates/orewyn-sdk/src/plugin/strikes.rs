//! What a plugin does when a projectile, a lightning bolt or a player hits a block that it
//! claims.
//! `#[orewyn::handlers]` writes this trait next to [`Handlers`](super::Handlers).

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// The hooks of a plugin for what hits its blocks. Each has a default that does nothing.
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

    /// A lightning bolt came down on a claimed block (`#[orewyn::lightning_struck]`, claim
    /// `lightning-strike`). The core does
    /// nothing of its own that the returned value could stop.
    #[cfg(orewyn_blocks)]
    fn lightning_struck(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
    ) -> bool {
        false
    }

    /// A player hits the claimed block at `at` (`#[orewyn::hit_block]`): the start of a dig
    /// that the instance accepts, in survival or adventure mode. The block is still there,
    /// also when the hit then breaks it at once.
    #[cfg(orewyn_blocks)]
    fn hit_block(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _at: crate::BlockPos,
        _player: crate::handles::PlayerHandle,
    ) {
    }
}
