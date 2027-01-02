//! What a tick changed in the blocks of a world.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::Released;

use super::block_changes::BlockChanges;
use super::effects::Cue;
use super::pistons::Push;
use crate::kernel::explosion::Blast;
use crate::kernel::inventory::Emptied;

/// The changes of one tick in one world, waiting to be sent.
#[derive(Debug, Default)]
pub(crate) struct Changed {
    /// The latest state of each block.
    pub blocks: BlockChanges,
    /// Chunks in which a biome changed.
    pub biomes: BTreeSet<ChunkPos>,
    /// What changed before the first block event of the tick, which clients must have before
    /// they play it.
    pub before_events: BlockChanges,
    /// Block events that clients play themselves, ahead of the changes that follow.
    pub events: Vec<Cue>,
    /// What players hear and see of them.
    pub cues: Vec<Cue>,
    /// Blocks that broke and have not dropped their loot: where, and the state they had.
    pub broken: Vec<(Pos, u32)>,
    /// Containers that broke in a plugin's call and have not dropped what they held.
    pub emptied: Vec<(Pos, Emptied)>,
    /// Mobs that blocks let appear and that are not there yet.
    pub spawns: Vec<(&'static str, [f64; 3], f32)>,
    /// Mobs that left a bucket and are not there yet.
    pub releases: Vec<Released>,
    /// Moving blocks that moved on, for the entities in their way.
    pub pushes: Vec<Push>,
    /// Explosions that are due.
    pub blasts: Vec<Blast>,
    /// The minecarts whose fuse was lit, by number.
    pub primed: Vec<u64>,
    /// The minecarts that fire broke, by number.
    pub wrecked: Vec<u64>,
}

impl Changed {
    /// Clients must see what came before a block event before they play it.
    pub(crate) fn before_event(&mut self) {
        if self.events.is_empty() {
            let before = std::mem::take(&mut self.blocks);
            self.before_events.append(before);
        }
    }
}
