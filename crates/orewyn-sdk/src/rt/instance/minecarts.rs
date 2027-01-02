//! The minecart hook of an instance, which only the `block-plugin` world has.

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;
use crate::plugin::MinecartHandlers;

forwarded! {
    /// The minecart hook of a plugin. Not for plugin code.
    trait MinecartInstance;
    impl for MinecartHandlers => MinecartHandlers;
    /// See [`MinecartHandlers::minecart_tick`].
    #[cfg(orewyn_blocks)]
    fn minecart_tick(
        ctx: &mut Ctx,
        level: &mut crate::blocks::Level<'_>,
        carts: &mut [crate::blocks::Minecart],
    );
}
