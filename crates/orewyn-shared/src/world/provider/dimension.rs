//! Whether a generator fills the dimension type of a world.

use super::{WorldCtx, WorldGenerator};
use crate::world::prelude::*;

/// Checks that `generator` fills the dimension type of a world.
///
/// # Errors
///
/// Names the world, the generator and the types that it supports.
pub fn check_dimension(
    generator: &dyn WorldGenerator,
    id: &str,
    world: &WorldCtx,
    dimension_type: &str,
) -> Result<(), String> {
    let types = generator.dimension_types(world)?;
    if types.iter().any(|t| t == dimension_type) {
        return Ok(());
    }
    Err(format!(
        "world `{}` has `type = \"{dimension_type}\"`, but its generator `{id}` supports only {}",
        world.world,
        types.join(", ")
    ))
}
