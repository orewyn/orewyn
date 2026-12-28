//! The clock of daylight detectors, as vanilla does.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use super::takes_up::DETECTOR;
use super::write::Editor;
use crate::kernel::tick::State;

/// Ticks between two readings of the sky.
const PERIOD: i64 = 20;

impl State {
    /// Takes up a detector of a chunk that was loaded.
    pub(crate) fn wake_detector(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let name = chunks
            .registry()
            .and_then(|r| r.block_name(chunks.state(pos)?));
        if name == Some(DETECTOR) {
            chunks.live.detectors.insert(pos);
        }
    }

    /// Lets the detectors in the loaded chunks that a player keeps active read the sky.
    pub(crate) fn tick_detectors(&mut self) {
        for (world, chunks) in &mut self.chunks {
            if chunks.now() % PERIOD != 0 || !chunks.has_sky_light() {
                continue;
            }
            let detectors: Vec<Pos> = chunks.live.detectors.iter().copied().collect();
            for pos in detectors {
                let [x, _, z] = pos;
                if chunks.full(ChunkPos::of_block(x, z)).is_none()
                    || !self.activity.in_footprint(world, x, z)
                {
                    continue;
                }
                let changed = self.blocks.changed.entry(world.clone()).or_default();
                let mut editor = Editor::new(chunks, changed);
                if let Some(state) = editor.chunks.state(pos).filter(|&s| {
                    let hook = orewyn_contracts::BlockHook::BlockEntityTick;
                    editor.chunks.ticks.claimed.owner(s, hook).is_none()
                }) {
                    editor.live(state, |live, level| live.tick(level, pos));
                }
            }
        }
    }
}
