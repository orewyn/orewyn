//! `setblock`, and what it shares with `fill`: vanilla's modes and messages
//! ([commands guide](../../../../docs/guides/commands.md)).

use std::sync::Arc;

use crate::model::command::Invocation;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::Source;
use super::block_arg;
use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

/// The modes of the commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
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
pub(super) struct Change {
    pub(super) target: u32,
    pub(super) mode: Mode,
    /// The block entity that each block of the target gets, when the command writes data.
    pub(super) entity: Option<Vec<u8>>,
    /// The positions whose block entity the command wrote.
    pub(super) written: Vec<Pos>,
}

impl Change {
    /// Changes one block as `setblock` and `fill` do. Returns whether it counts, and whether
    /// its neighbours are to be told.
    pub(super) fn apply(
        &mut self,
        editor: &mut Editor<'_>,
        pos: Pos,
        target: Option<u32>,
    ) -> (bool, bool) {
        let air = editor.chunks.air();
        let old = editor.chunks.state(pos).unwrap_or(air);
        let destroyed = self.mode == Mode::Destroy && old != air;
        if destroyed {
            editor.changed.broken.push((pos, old));
            let left = editor.left_behind(old, air);
            editor.set(pos, left, true);
        }
        let Some(mut state) = target else {
            return (destroyed, false);
        };
        if self.mode != Mode::Strict {
            state = editor.shaped(pos, state);
        }
        let placed = editor.chunks.state(pos) != Some(state) && editor.set(pos, state, false);
        // Only the blocks of the target take the data, not the air of a hollow box.
        let filled = target == Some(self.target) && self.fill_entity(editor, pos);
        let changed = placed || filled;
        (destroyed || changed, changed && self.mode != Mode::Strict)
    }

    /// Writes the data of the command into the block at `pos`; false when it has it already.
    fn fill_entity(&mut self, editor: &mut Editor<'_>, pos: Pos) -> bool {
        let Some(entity) = &self.entity else {
            return false;
        };
        let name = |state| editor.chunks.registry()?.block_name(state);
        // Placing can turn the block into another one, which the data does not fit.
        if editor.chunks.state(pos).and_then(name) != name(self.target)
            || editor.chunks.block_entity(pos) == Some(entity.as_slice())
        {
            return false;
        }
        editor.chunks.set_block_entity(pos, entity.clone());
        self.written.push(pos);
        true
    }

    /// A change of the command's block argument.
    pub(super) fn of(st: &State, registry: &BlockRegistry, i: &Invocation) -> Result<Self, String> {
        let (target, data) = block_arg::state(registry, i.arg("block"))?;
        let data = st.block_data(data)?;
        Ok(Self {
            target,
            mode: Mode::of(i.arg("mode")),
            entity: st.entity_with(registry, target, data.as_ref()),
            written: Vec::new(),
        })
    }

    /// What a block of the box becomes: nothing inside an outline, air inside a hollow box.
    pub(super) fn at(&self, air: u32, pos: Pos, [low, high]: [Pos; 2]) -> Option<u32> {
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
    pub(super) fn block_pos(&self, by: &Source, world: &str, text: &str) -> Result<Pos, String> {
        let [x, y, z] = self
            .vec3(by, text, false)
            .ok_or("Expected a block position")?;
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

    pub(super) fn registry_of(&self, world: &str) -> Result<Arc<BlockRegistry>, String> {
        self.chunks
            .get(world)
            .and_then(crate::kernel::chunks::WorldChunks::registry_arc)
            .ok_or_else(|| "That position is not loaded".to_owned())
    }

    fn try_set_block(&mut self, by: &Source, i: &Invocation) -> Result<String, String> {
        let world = by.world.clone();
        let pos = self.block_pos(by, &world, i.arg("pos"))?;
        let registry = self.registry_of(&world)?;
        let mut change = Change::of(self, &registry, i)?;
        if change.mode == Mode::Destroy {
            self.empty_container(&world, pos, false);
        }
        let failed = || "Could not set the block".to_owned();
        let chunks = self.chunks.get_mut(&world).ok_or_else(failed)?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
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
        for pos in change.written {
            self.command_filled(&world, pos);
            self.block_entity_written(&world, pos);
        }
        let [x, y, z] = pos;
        Ok(format!("Changed the block at {x}, {y}, {z}"))
    }
}

pub(super) fn set_block(st: &mut State, by: &Source, i: &Invocation) {
    match st.try_set_block(by, i) {
        Ok(said) => st.success(by, &said),
        Err(why) => st.reply(by, &why),
    }
}
