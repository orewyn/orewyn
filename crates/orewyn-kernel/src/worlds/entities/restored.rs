//! What `restore` refuses up front. A falling block, primed TNT and a loose item or orb have
//! data without which there is nothing to place, so a plugin hears why instead of nothing.

use orewyn_shared::world::{BlockRegistry, Vec3};

use crate::model::item::{ContainerFormat, ItemTable};
use crate::model::{StructureEntity, StructureThing};

/// Whether the entity of the type `id` that was read as `read` can be placed. The other
/// types are left to the load, which leaves out what it cannot read.
pub(super) fn usable(
    format: &dyn ContainerFormat,
    table: &ItemTable,
    blocks: &BlockRegistry,
    id: &str,
    read: &StructureEntity,
) -> bool {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    if !matches!(name, "falling_block" | "tnt" | "item" | "experience_orb") {
        return true;
    }
    let finite = |v: Vec3| <[f64; 3]>::from(v).iter().all(|a| a.is_finite());
    match format.read_entity(&read.nbt, blocks) {
        Some(StructureThing::Fall(fall)) => {
            let air = matches!(
                blocks.block_name(fall.state),
                Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
            );
            !air && finite(fall.position) && finite(fall.motion)
        }
        Some(StructureThing::Entity(e)) => {
            let held = e
                .loose
                .as_ref()
                .is_some_and(|l| l.item.is_empty() || format.read_stack(table, &l.item).is_some());
            held && finite(e.position) && finite(e.motion)
        }
        _ => false,
    }
}
