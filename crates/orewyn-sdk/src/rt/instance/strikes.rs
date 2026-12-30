//! The projectile hook of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::StrikeHandlers;

forwarded! {
    /// The projectile hook of a plugin. Not for plugin code.
    trait StrikeInstance;
    impl for StrikeHandlers => StrikeHandlers;
    /// See [`StrikeHandlers::struck`].
    #[cfg(orewyn_blocks)]
    fn struck(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        strike: &crate::blocks::Strike,
    ) -> crate::blocks::StrikeOutcome;
    /// See [`StrikeHandlers::lightning_struck`].
    #[cfg(orewyn_blocks)]
    fn lightning_struck(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
    ) -> bool;
}
