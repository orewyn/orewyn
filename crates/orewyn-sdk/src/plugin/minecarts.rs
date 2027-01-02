//! What a plugin that moves the minecarts does with them. `#[orewyn::handlers]` writes this
//! trait next to [`Handlers`](super::Handlers).

#[cfg(orewyn_blocks)]
use crate::ctx::Ctx;

/// The minecart hook of a plugin. It has a default that does nothing.
pub trait MinecartHandlers {
    /// Moves the minecarts of one world by one tick (`#[orewyn::minecart_tick]`,
    /// `minecarts = true`). The core moves none of them: a cart that the handler leaves as it
    /// is stays where it is. A call holds at most 256 carts.
    #[cfg(orewyn_blocks)]
    fn minecart_tick(
        &mut self,
        _ctx: &mut Ctx,
        _level: &mut crate::blocks::Level<'_>,
        _carts: &mut [crate::blocks::Minecart],
    ) {
    }
}
