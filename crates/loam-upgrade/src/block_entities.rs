//! One block entity and the item stacks in it.

use loam_protocol::NbtCompound;

use crate::fixer::{FixError, Fixer};

/// Applies the block entity and item hooks of `fixer`.
// ponytail: item stacks are not walked yet; the item steps add the walk here.
pub(crate) fn apply(fixer: &Fixer, entity: &mut NbtCompound) -> Result<(), FixError> {
    fixer.block_entity.map_or(Ok(()), |f| f(entity))
}
