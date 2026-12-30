//! One tick of a bolt, as vanilla does, and what it does to blocks.

use orewyn_shared::world::behaviour::{BlockView as _, Lightning as Part, Pos};
use orewyn_shared::world::ticks::Reaction;

use super::Bolt;
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;
use crate::model::Difficulty;

/// The extra places that the first fire of a bolt tries.
const FIRST_FLAMES: u32 = 4;
/// How far below the bolt the struck block is.
const BELOW: f64 = 1.0e-6;

/// The block that a position is in.
pub(super) fn block_at([x, y, z]: [f64; 3]) -> Pos {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    let block = [x, y, z].map(|v| v.floor() as i32);
    block
}

impl State {
    /// One tick of a bolt at `at`. False once it is gone.
    pub(super) fn tick_bolt(&mut self, world: &str, at: [f64; 3], bolt: &mut Bolt) -> bool {
        if bolt.life == 2 {
            let difficulty = self.difficulty_of(world);
            if matches!(difficulty, Difficulty::Normal | Difficulty::Hard) {
                self.bolt_fire(world, at, FIRST_FLAMES, bolt);
            }
            let below = block_at([at[0], at[1] - BELOW, at[2]]);
            self.bolt_blocks(world, below, Part::Struck, bolt);
        }
        bolt.life -= 1;
        if bolt.life < 0 {
            if bolt.flashes == 0 {
                return false;
            }
            if bolt.life < -i32::try_from(bolt.random.next_below(10)).unwrap_or(0) {
                bolt.flashes -= 1;
                bolt.life = 1;
                self.bolt_fire(world, at, 0, bolt);
            }
        }
        if bolt.life >= 0 && !bolt.visual_only {
            self.bolt_hits(world, at, bolt);
        }
        true
    }

    fn bolt_fire(&mut self, world: &str, at: [f64; 3], extra: u32, bolt: &mut Bolt) {
        if !bolt.visual_only {
            self.bolt_blocks(world, block_at(at), Part::Fire(extra), bolt);
        }
    }

    /// Lets the blocks at `pos` take a part of the strike.
    fn bolt_blocks(&mut self, world: &str, pos: Pos, part: Part, bolt: &mut Bolt) {
        let watched = self.watched_changes();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = Editor::new(chunks, changed);
        // A rod takes its power before the cleaning turns it into another one.
        if part == Part::Struck
            && let Some(state) = editor.chunks.state(pos)
        {
            editor.live(state, |live, level| live.lightning(level, pos));
        }
        let part = match part {
            Part::Struck if self.strike_claimed(world, pos) => Part::Taken,
            part => part,
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let editor = Editor::new(chunks, changed);
        let chunks = &*editor.chunks;
        let reactions: Vec<Reaction> = chunks
            .block_providers()
            .map(|b| b.lightning(&chunks.near(), pos, part, &mut bolt.random))
            .collect();
        if matches!(part, Part::Fire(_)) {
            let lit: usize = reactions.iter().map(|r| r.changes.len()).sum();
            bolt.fires += u32::try_from(lit).unwrap_or(0);
        }
        let mut reactor = Reactor {
            editor,
            world,
            actor: None,
            watched,
            deferred: &mut self.blocks.deferred,
        };
        for reaction in reactions {
            reactor.react(reaction);
        }
    }
}
