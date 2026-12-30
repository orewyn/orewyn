//! The composter hook of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::CompostHandlers;

forwarded! {
    /// The composter hook of a plugin. Not for plugin code.
    trait CompostInstance;
    impl for CompostHandlers => CompostHandlers;
    /// See [`CompostHandlers::composted`].
    #[cfg(orewyn_blocks)]
    fn composted(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        at: crate::BlockPos,
        item: &str,
    ) -> bool;
}
