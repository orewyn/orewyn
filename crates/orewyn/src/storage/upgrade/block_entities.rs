//! One block entity: the hooks of a step on it, on each item stack in it, however deep,
//! and on each block entity inside those stacks.

// ponytail: two vanilla steps are not made. 4061 leaves a trial chamber spawner's
// configs inline instead of naming the registry entry (both load; add a table of the
// vanilla configs as `v4061_trial_configs`). The item in a text's `show_item` hover
// event is not upgraded (walk it from `text::each_component`).

mod entity;
pub(crate) mod rename;
pub(crate) mod text;
pub(crate) mod util;
pub(crate) mod walk;

use crate::protocol::NbtCompound;

use crate::storage::upgrade::fixer::{FixError, Fixer};
use walk::Node;

/// Applies the block entity and item hooks of `fixer`, the innermost data first, as
/// the vanilla server does.
pub(crate) fn apply(fixer: &Fixer, entity: &mut NbtCompound) -> Result<(), FixError> {
    if fixer.block_entity.is_none() && fixer.item.is_none() {
        return Ok(());
    }
    walk::block_entity(entity, &mut |node, data| {
        let hook = match node {
            Node::Item => fixer.item,
            Node::BlockEntity => fixer.block_entity,
            Node::Entity => return entity::apply(fixer, data),
        };
        hook.map_or(Ok(()), |f| f(data))
    })
}

#[cfg(test)]
mod tests;
