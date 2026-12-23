//! `setblock` and `fill`, with vanilla's modes, messages and limit
//! ([commands guide](../../../../docs/guides/commands.md)).

use std::sync::Arc;

use orewyn_model::command::Invocation;
use orewyn_world::BlockRegistry;
use orewyn_world::behaviour::{BlockView, Pos};

use super::Source;
use super::block_arg::{self, Predicate};
use super::players::coordinates;
use crate::blocks::write::Editor;
use crate::tick::State;

/// The default of the game rule `max_block_modifications`.
// ponytail: the rule is not read. Upgrade path: the game rules of a world, when the kernel
// holds them.
const MAX_BLOCKS: u64 = 32_768;

/// The modes of the commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Replace,
    Keep,
    Destroy,
    Hollow,
    Outline,
    Strict,
}

impl Mode {
    fn of(word: &str) -> Self {
        match word {
            "keep" => Self::Keep,
            "destroy" => Self::Destroy,
            "hollow" => Self::Hollow,
            "outline" => Self::Outline,
            "strict" => Self::Strict,
            _ => Self::Replace,
        }
    }
}

/// One change of one command.
struct Change {
    target: u32,
    mode: Mode,
}

impl Change {
    /// Changes one block as `setblock` and `fill` do. Returns whether it counts, and whether
    /// its neighbours are to be told.
    fn apply(&self, editor: &mut Editor<'_>, pos: Pos, target: Option<u32>) -> (bool, bool) {
        let air = editor.chunks.air();
        let old = editor.chunks.state(pos).unwrap_or(air);
        let destroyed = self.mode == Mode::Destroy && old != air;
        if destroyed {
            // Nothing drops: there are no items on the ground yet.
            let left = editor.left_behind(old, air);
            editor.set(pos, left, true);
        }
        let Some(mut state) = target else {
            return (destroyed, false);
        };
        if self.mode != Mode::Strict {
            state = editor.shaped(pos, state);
        }
        if editor.chunks.state(pos) == Some(state) || !editor.set(pos, state, false) {
            return (destroyed, false);
        }
        (true, self.mode != Mode::Strict)
    }

    /// What a block of the box becomes: nothing inside an outline, air inside a hollow box.
    fn at(&self, air: u32, pos: Pos, [low, high]: [Pos; 2]) -> Option<u32> {
        let inside = (0..3).all(|i| pos[i] != low[i] && pos[i] != high[i]);
        match self.mode {
            Mode::Outline if inside => None,
            Mode::Hollow if inside => Some(air),
            _ => Some(self.target),
        }
    }
}

impl State {
    /// The block that a position argument names, in a loaded chunk of the sender's world.
    fn block_pos(&self, by: Source, world: &str, text: &str) -> Result<Pos, String> {
        let here = self.position_of(by).block();
        let [x, y, z] = coordinates(text, here).ok_or("Expected a block position")?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a cast of floats saturates"
        )]
        let pos = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
        let chunks = self
            .chunks
            .get(world)
            .ok_or("That position is not loaded")?;
        if !chunks.in_build_height(pos[1]) {
            return Err("That position is out of this world!".to_owned());
        }
        chunks.state(pos).ok_or("That position is not loaded")?;
        Ok(pos)
    }

    fn registry_of(&self, world: &str) -> Result<Arc<BlockRegistry>, String> {
        self.chunks
            .get(world)
            .and_then(crate::chunks::WorldChunks::registry_arc)
            .ok_or_else(|| "That position is not loaded".to_owned())
    }

    fn try_set_block(&mut self, by: Source, i: &Invocation) -> Result<String, String> {
        let world = self.world_of_source(by);
        let pos = self.block_pos(by, &world, i.arg("pos"))?;
        let registry = self.registry_of(&world)?;
        let change = Change {
            target: block_arg::state(&registry, i.arg("block"))?,
            mode: Mode::of(i.arg("mode")),
        };
        let failed = || "Could not set the block".to_owned();
        let chunks = self.chunks.get_mut(&world).ok_or_else(failed)?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor { chunks, changed };
        let air = editor.chunks.air();
        let current = editor.chunks.state(pos);
        if change.mode == Mode::Keep && current != Some(air) {
            return Err(failed());
        }
        // Air onto air in `destroy` mode places nothing and is no failure.
        let nothing = change.mode == Mode::Destroy && change.target == air && current == Some(air);
        let (placed, tell) = change.apply(&mut editor, pos, Some(change.target));
        if !placed && !nothing {
            return Err(failed());
        }
        if tell {
            editor.notify(pos);
        }
        let [x, y, z] = pos;
        Ok(format!("Changed the block at {x}, {y}, {z}"))
    }

    fn try_fill(&mut self, by: Source, i: &Invocation) -> Result<String, String> {
        let world = self.world_of_source(by);
        let from = self.block_pos(by, &world, i.arg("from"))?;
        let to = self.block_pos(by, &world, i.arg("to"))?;
        let registry = self.registry_of(&world)?;
        let change = Change {
            target: block_arg::state(&registry, i.arg("block"))?,
            mode: Mode::of(i.arg("mode")),
        };
        let filter: Option<Predicate> = i
            .args
            .get("filter")
            .map(|f| block_arg::predicate(&registry, &self.commands.block_tags, f))
            .transpose()?;
        let low: Pos = std::array::from_fn(|a| from[a].min(to[a]));
        let high: Pos = std::array::from_fn(|a| from[a].max(to[a]));
        let area = (0..3)
            .map(|a| u64::from(high[a].abs_diff(low[a])) + 1)
            .fold(1u64, u64::saturating_mul);
        if area > MAX_BLOCKS {
            return Err(format!(
                "Too many blocks in the specified area (maximum {MAX_BLOCKS}, but specified \
                 {area})"
            ));
        }
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("That position is not loaded")?;
        // Vanilla loads the chunks between the corners; the kernel refuses instead.
        for x in (low[0] >> 4)..=(high[0] >> 4) {
            for z in (low[2] >> 4)..=(high[2] >> 4) {
                if chunks.state([x * 16, low[1], z * 16]).is_none() {
                    return Err("That position is not loaded".to_owned());
                }
            }
        }
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor { chunks, changed };
        let air = editor.chunks.air();
        let (mut count, mut told) = (0u64, Vec::new());
        // Vanilla's order: x first, then y, then z.
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let pos = [x, y, z];
                    let Some(current) = editor.chunks.state(pos) else {
                        continue;
                    };
                    let kept = change.mode == Mode::Keep && current != air;
                    let filtered = filter
                        .as_ref()
                        .is_some_and(|f| !f.holds(&registry, current));
                    if kept || filtered {
                        continue;
                    }
                    let (counts, tell) =
                        change.apply(&mut editor, pos, change.at(air, pos, [low, high]));
                    count += u64::from(counts);
                    if tell {
                        told.push(pos);
                    }
                }
            }
        }
        for pos in told {
            editor.notify(pos);
        }
        if count == 0 {
            return Err("No blocks were filled".to_owned());
        }
        Ok(format!("Successfully filled {count} block(s)"))
    }
}

pub(super) fn set_block(st: &mut State, by: Source, i: &Invocation) {
    let (Ok(said) | Err(said)) = st.try_set_block(by, i);
    st.reply(by, &said);
}

pub(super) fn fill(st: &mut State, by: Source, i: &Invocation) {
    let (Ok(said) | Err(said)) = st.try_fill(by, i);
    st.reply(by, &said);
}
