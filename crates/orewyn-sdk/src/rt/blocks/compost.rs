//! `compost` of the behaviour export.

use alloc::string::String;

use super::{pos, with_level};
use crate::world::host::types::handles::WorldHandle as WitWorld;

/// `compost` of the behaviour export.
///
/// # Errors
///
/// When the plugin has not been initialised.
pub fn compost(world: WitWorld, seed: u64, at: u64, item: &str) -> Result<bool, String> {
    with_level(world, seed, |inst, ctx, level| {
        inst.composted(ctx, level, pos(at), item)
    })
}
