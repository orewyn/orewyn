//! The blocks that a world keeps the places of from the moment they are set.

use orewyn_shared::world::{BlockEntity, BlockPos, BlockRegistry};

use super::live::LiveState;
use crate::model::item::ContainerData;

pub(super) const DETECTOR: &str = "minecraft:daylight_detector";

impl LiveState {
    /// Takes up what lives at `at`, where a block named `name` replaced another one. Returns
    /// the block entity that it has from the start, as vanilla's hoppers, beacons and
    /// conduits do: a loaded chunk finds them by it.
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
            self.spawners.insert(pos, None);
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
                    crate::kernel::testing::born(format.as_ref(), name?, registry.state(state)?)?
                }
            },
        };
        Some(BlockEntity { pos: at, nbt })
    }
}
