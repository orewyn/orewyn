//! What a world takes up of a block from the moment it is set: its block entity, and its place
//! where the world has to find it again.

use orewyn_shared::world::{BlockEntity, BlockPos, BlockRegistry};

use super::live::LiveState;
use crate::kernel::inventory::container::Kind;
use crate::model::SignEdit;
use crate::model::item::{ContainerData, ContainerFormat};

pub(super) const DETECTOR: &str = "minecraft:daylight_detector";

impl LiveState {
    /// Takes up what lives at `at`, where a block named `name` replaced another one. Returns
    /// the block entity that it has from the start, as every block of vanilla with one does:
    /// plugins list them, and a loaded chunk finds hoppers, beacons and conduits by it.
    pub(crate) fn takes_up(
        &mut self,
        at: BlockPos,
        registry: &BlockRegistry,
        state: u32,
    ) -> Option<BlockEntity> {
        let name = registry.block_name(state);
        let pos = [at.x, at.y, at.z];
        let hopper = name == Some("minecraft:hopper");
        if hopper {
            self.hoppers.add(pos);
        } else {
            self.hoppers.remove(pos);
        }
        let detector = name == Some(DETECTOR);
        if detector {
            self.detectors.insert(pos);
        } else {
            self.detectors.remove(&pos);
        }
        let source = name.and_then(crate::kernel::beacons::entity_of);
        if source.is_some() {
            self.sources.entry(pos).or_default();
        }
        let hive = name.and_then(crate::kernel::hives::entity_of);
        if hive.is_some() {
            self.hives.insert(pos);
        }
        let spawner = name.and_then(crate::kernel::spawners::entity_of);
        if spawner.is_some() {
            self.spawners
                .insert(pos, crate::kernel::spawners::Spawner::default());
        } else {
            self.spawners.remove(&pos);
        }
        let format = self.items.as_ref().and_then(|d| d.format.clone())?;
        let container = source
            .or_else(|| hopper.then_some("minecraft:hopper"))
            .or_else(|| detector.then_some(DETECTOR));
        let nbt = match container {
            Some(entity) => format.write(&[], entity, &ContainerData::default()),
            None => match hive.or(spawner) {
                Some(entity) => format.with_data(entity, &[]),
                None => {
                    crate::kernel::testing::born(format.as_ref(), name?, registry.state(state)?)
                        .or_else(|| empty(format.as_ref(), name?, registry))?
                }
            },
        };
        Some(BlockEntity { pos: at, nbt })
    }
}

/// The block entity of a block that holds nothing yet, if the block named `name` has one.
fn empty(format: &dyn ContainerFormat, name: &str, registry: &BlockRegistry) -> Option<Vec<u8>> {
    let kind = registry.block_entity_of(name)?;
    if Kind::of(name).and_then(Kind::entity).is_some() {
        return Some(format.write(&[], kind, &ContainerData::default()));
    }
    // A sign has both of its faces from the start.
    if matches!(kind, "minecraft:sign" | "minecraft:hanging_sign") {
        let blank = SignEdit::Glow {
            front: true,
            on: false,
        };
        return format.edit_sign(&[], kind, &blank);
    }
    Some(format.with_data(kind, &[]))
}
