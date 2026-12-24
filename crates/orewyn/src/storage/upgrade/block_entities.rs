//! One block entity or entity: the hooks of a step on it, on each item stack, block
//! entity and entity in it, however deep.

// ponytail: two vanilla steps are not made. 4061 leaves a trial chamber spawner's
// configs inline instead of naming the registry entry (both load; add a table of the
// vanilla configs as `v4061_trial_configs`). The item in a text's `show_item` hover
// event is not upgraded (walk it from `text::each_component`).

pub(crate) mod rename;
pub(crate) mod text;
pub(crate) mod util;
pub(crate) mod walk;

use crate::protocol::NbtCompound;

use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;
use walk::Node;

/// The last `DataVersion` step for which a thrown trident's stack is in `Trident`.
const TRIDENT_KEY_UNTIL: i32 = 3685;

/// Applies the hooks of `fixer` to a block entity and everything in it, the innermost
/// data first, as the vanilla server does.
pub(crate) fn apply(fixer: &Fixer, block_entity: &mut NbtCompound) -> Result<(), FixError> {
    if idle(fixer) {
        return Ok(());
    }
    walk::block_entity(block_entity, &mut |node, data| visit(fixer, node, data))
}

/// [`apply`] for an entity.
pub(crate) fn apply_entity(fixer: &Fixer, entity: &mut NbtCompound) -> Result<(), FixError> {
    if idle(fixer) {
        return Ok(());
    }
    walk::entity(entity, &mut |node, data| visit(fixer, node, data))
}

fn idle(fixer: &Fixer) -> bool {
    fixer.block_entity.is_none() && fixer.item.is_none() && fixer.entity.is_none()
}

fn visit(fixer: &Fixer, node: Node, data: &mut NbtCompound) -> Result<(), FixError> {
    let hook = match node {
        Node::Item => fixer.item,
        Node::BlockEntity => fixer.block_entity,
        Node::Entity => {
            if fixer.version <= TRIDENT_KEY_UNTIL {
                child(data, "Trident", |stack| {
                    walk::item(stack, &mut |node, data| visit(fixer, node, data))
                })?;
            }
            fixer.entity
        }
    };
    hook.map_or(Ok(()), |f| f(data))
}

#[cfg(test)]
mod tests;
