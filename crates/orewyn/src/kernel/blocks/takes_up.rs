//! The blocks that a world keeps the places of from the moment they are set.

use orewyn_shared::world::{BlockEntity, BlockPos};

use super::live::LiveState;
use crate::model::item::ContainerData;

impl LiveState {
    /// Takes up what lives at `at`, where a block named `name` replaced another one. Returns
    /// the block entity that it has from the start, as vanilla's hoppers, beacons and
    /// conduits do: a loaded chunk finds them by it.
    pub(crate) fn takes_up(&mut self, at: BlockPos, name: Option<&str>) -> Option<BlockEntity> {
        let pos = [at.x, at.y, at.z];
        let hopper = name == Some("minecraft:hopper");
        if hopper {
            self.hoppers.add(pos);
        } else {
            self.hoppers.remove(pos);
        }
        let source = name.and_then(crate::kernel::beacons::entity_of);
        if source.is_some() {
            self.sources.entry(pos).or_default();
        }
        let entity = source.or_else(|| hopper.then_some("minecraft:hopper"))?;
        let format = self.items.as_ref().and_then(|d| d.format.clone())?;
        let nbt = format.write(&[], entity, &ContainerData::default());
        Some(BlockEntity { pos: at, nbt })
    }
}
