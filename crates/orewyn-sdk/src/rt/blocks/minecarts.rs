//! `minecart-ticks` of the behaviour export.

use alloc::string::String;
use alloc::vec::Vec;

use super::{WitWorld, with_level};
use crate::blocks::Minecart;
use crate::world::exports::orewyn::block::behaviour::{
    Minecart as WitCart, MinecartMove as WitMove,
};

/// `minecart-ticks` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn minecart_ticks(
    world: WitWorld,
    seed: u64,
    carts: &[WitCart],
) -> Result<Vec<WitMove>, String> {
    let mut carts: Vec<Minecart> = carts.iter().map(Minecart::from_wit).collect();
    with_level(world, seed, |inst, ctx, level| {
        inst.minecart_tick(ctx, level, &mut carts);
        carts.iter().map(Minecart::to_wit).collect()
    })
}
