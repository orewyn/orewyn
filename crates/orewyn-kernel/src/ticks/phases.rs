//! The parts of the tick step that go world by world, so that the plugins that claim blocks
//! are called between them.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use crate::kernel::blocks::react::{Reactor, Watched};
use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

/// The most rounds of block events in a tick.
const EVENT_ROUNDS: u32 = 1024;

/// A world that ticks: its name, the chunks that tick and those that get random ticks, and the
/// random tick speed.
pub(super) type Ticking = (String, BTreeSet<ChunkPos>, Option<BTreeSet<ChunkPos>>, u32);

impl State {
    /// Runs `run` on the blocks of a world.
    pub(super) fn in_world(
        &mut self,
        world: &str,
        watched: &Watched,
        run: impl FnOnce(&mut Reactor<'_>),
    ) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut reactor = Reactor {
            editor: Editor::new(chunks, changed),
            world,
            actor: None,
            watched: *watched,
            deferred: &mut self.blocks.deferred,
        };
        run(&mut reactor);
    }

    /// The block events of the tick, and those that plugins raise while they run.
    pub(super) fn run_block_phase(&mut self, ticking: &[Ticking], watched: &Watched) {
        // ponytail: a chain of events that plugins feed without end stops after this many
        // rounds and goes on in the next tick.
        for _ in 0..EVENT_ROUNDS {
            for (world, active, ..) in ticking {
                self.in_world(world, watched, |reactor| {
                    reactor.editor.run_block_events(active);
                });
            }
            if !self.run_claimed() {
                return;
            }
        }
    }
}
