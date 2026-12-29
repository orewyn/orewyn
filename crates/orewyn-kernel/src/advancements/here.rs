//! Where a player is: the block that it stands on and the structures around it.

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::{DeedBlock, Whereabouts};

/// How far below the feet the block that carries a player is looked for, as vanilla does.
const BELOW: f64 = 1.0e-5;

impl WorldChunks {
    /// The structures with a piece at `pos`, of the starts that have been read.
    pub(super) fn structures_holding(&self, pos: [i32; 3]) -> Vec<String> {
        let starts = self.starts_at(ChunkPos::of_block(pos[0], pos[2]));
        let holds = |b: &[i32; 6]| (0..3).all(|i| (b[i]..=b[i + 3]).contains(&pos[i]));
        starts
            .iter()
            .filter(|start| start.pieces.iter().any(holds))
            .map(|start| start.id.clone())
            .collect()
    }
}

impl State {
    /// The block that carries the player, `None` in the air.
    ///
    /// `ponytail:` the block under the middle of the feet, or the one below it where that
    /// is air, as on a fence. A player who overhangs an edge stands on air. Upgrade path:
    /// the block that physics finds to carry the body.
    pub(super) fn stepping_on(&self, player: EntityId) -> Option<(DeedBlock, Whereabouts)> {
        if !self.bodies.get(&player)?.on_ground {
            return None;
        }
        let [x, y, z] = self.activity.positions.get(&player)?.block();
        let [x, y, z] = block_of([x, y - BELOW, z]);
        [y, y.saturating_sub(1)].into_iter().find_map(|y| {
            let block = self.deed_block(player, [x, y, z])?;
            if block.name == "minecraft:air" {
                return None;
            }
            let centre = [x, y, z].map(|v| f64::from(v) + 0.5);
            Some((block, self.whereabouts(player, centre)?))
        })
    }

    /// Reads the structures around the player, for where it is to be told of them.
    ///
    /// `ponytail:` they are read through the spawning provider, so a world without one has
    /// none. Upgrade path: read the chunk's structure data without it.
    pub(super) fn read_structures(&mut self, player: EntityId) {
        let Some([x, _, z]) = self.activity.positions.get(&player).map(Position::block) else {
            return;
        };
        let [x, _, z] = block_of([x, 0.0, z]);
        let world = self.members.get(&player);
        if let Some(chunks) = world.and_then(|w| self.chunks.get_mut(w)) {
            chunks.index_structures(&mut vec![ChunkPos::of_block(x, z)], |_| true);
        }
    }
}
