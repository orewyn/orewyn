//! The chunks whose blocks tick, kept until a viewer goes to another chunk, the simulation
//! distance changes or a ticket comes or goes.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::WorldChunks;
use crate::model::tickets::TicketKind;

/// The chunks that tick: those within the simulation distance of a viewer, and those that a
/// ticket keeps ticking.
#[derive(Debug, Clone, Default)]
pub(crate) struct Active {
    pub(crate) blocks: Arc<BTreeSet<ChunkPos>>,
    /// Those that get random ticks. The outer ring of a ticket gets none.
    pub(crate) random: Arc<BTreeSet<ChunkPos>>,
}

/// The active chunks of a world, and what they follow from.
#[derive(Debug, Default)]
pub(super) struct KeptActive {
    active: Active,
    /// The chunks that viewers stand in, sorted, each once.
    viewers: Vec<ChunkPos>,
    distance: i32,
    tickets: Vec<(ChunkPos, TicketKind)>,
}

impl WorldChunks {
    /// The chunks that tick for viewers that stand in the chunks `viewers`.
    pub(crate) fn active(&mut self, mut viewers: Vec<ChunkPos>, distance: i32) -> Active {
        viewers.sort_unstable();
        viewers.dedup();
        let last = &self.ticks.active;
        if last.viewers == viewers
            && last.distance == distance
            && self.kept.held().eq(last.tickets.iter().copied())
        {
            return last.active.clone();
        }
        let mut blocks = BTreeSet::new();
        for at in &viewers {
            let side = |c: i32| c.saturating_sub(distance)..=c.saturating_add(distance);
            for x in side(at.x) {
                blocks.extend(side(at.z).map(|z| ChunkPos { x, z }));
            }
        }
        // Tickets make the two sets differ.
        let active = if self.kept.is_empty() {
            let blocks = Arc::new(blocks);
            let random = Arc::clone(&blocks);
            Active { blocks, random }
        } else {
            let mut random = blocks.clone();
            self.kept.ticking(&mut blocks, &mut random);
            Active {
                blocks: Arc::new(blocks),
                random: Arc::new(random),
            }
        };
        self.ticks.active = KeptActive {
            active: active.clone(),
            viewers,
            distance,
            tickets: self.kept.held().collect(),
        };
        active
    }
}
