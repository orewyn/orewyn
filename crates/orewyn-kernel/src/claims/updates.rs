//! The updates, events and drops that a claim causes itself while it moves blocks
//! ([ADR-0785](../../../../docs/adr/ADR-0785-plugins-move-blocks-over-ticks.md)).

use orewyn_shared::world::behaviour::{BlockLevel, Effect, Side};
use orewyn_shared::world::packed;

use super::level::Level;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use orewyn_contracts::contracts::Handle;

/// The sides as their numbers: down, up, north, south, west, east.
const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// The side of a number.
///
/// # Errors
///
/// A number above 5.
pub fn side_of(number: u8) -> Result<Side, String> {
    let side = SIDES.get(usize::from(number)).copied();
    side.ok_or_else(|| format!("no side has the number {number}"))
}

impl Level {
    /// The number of the block of a state that a plugin names.
    fn block_of(&self, state: u32) -> Result<u32, String> {
        self.known(state)?;
        Ok(self.chunks.block_of(state))
    }

    /// Queues an update of the neighbours of `at` as from a block of `source`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, or too many writes.
    pub fn update_neighbours(
        &mut self,
        world: Handle,
        at: u64,
        source: u32,
        except: Option<u8>,
    ) -> Result<Vec<u64>, String> {
        self.check(world)?;
        let block = self.block_of(source)?;
        let except = except.map(side_of).transpose()?;
        self.update(|editor| editor.update_neighbours(packed::block_at(at).into(), block, except))
    }

    /// Queues an update of the block at `at` as from a block of `source`.
    ///
    /// # Errors
    ///
    /// As [`Self::update_neighbours`].
    pub fn notify(&mut self, world: Handle, at: u64, source: u32) -> Result<Vec<u64>, String> {
        self.check(world)?;
        let block = self.block_of(source)?;
        self.update(|editor| BlockLevel::notify(editor, packed::block_at(at).into(), block))
    }

    /// Tells the block at `at` to take its shape from the neighbour on `side`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a side that does not exist, or too many writes.
    pub fn shape_update(&mut self, world: Handle, at: u64, side: u8) -> Result<Vec<u64>, String> {
        self.check(world)?;
        let side = side_of(side)?;
        self.update(|editor| editor.shape_update(packed::block_at(at).into(), side))
    }

    fn update(&mut self, run: impl FnOnce(&mut Editor<'_>)) -> Result<Vec<u64>, String> {
        self.count()?;
        self.journaled(None, |editor| {
            run(editor);
            Ok(())
        })
    }

    /// `state` as its neighbours would shape it at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a state that does not exist.
    pub fn shaped(&mut self, world: Handle, at: u64, state: u32) -> Result<u32, String> {
        self.check(world)?;
        self.known(state)?;
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        Ok(BlockLevel::shaped(
            &mut editor,
            packed::block_at(at).into(),
            state,
        ))
    }

    /// Drops the loot of `state` at `at`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, or too many writes.
    pub fn drop_resources(&mut self, world: Handle, at: u64, state: u32) -> Result<(), String> {
        self.check(world)?;
        self.known(state)?;
        self.count()?;
        self.changed
            .broken
            .push((packed::block_at(at).into(), state));
        Ok(())
    }

    /// Raises a block event of a block of `state` at `at` for the clients.
    ///
    /// # Errors
    ///
    /// Another world than the call's, a state that does not exist, or too many writes.
    pub fn show_event(
        &mut self,
        world: Handle,
        at: u64,
        state: u32,
        (action, param): (u8, u8),
    ) -> Result<(), String> {
        self.check(world)?;
        self.known(state)?;
        let registry = self.chunks.registry();
        let block = registry.and_then(|r| r.vanilla_block(state));
        let block = block.ok_or("this instance has no block registry")?;
        self.count()?;
        self.changed.before_event();
        let effect = Effect::Block {
            action,
            param,
            block,
        };
        let cue = Cue::new(packed::block_at(at).into(), effect);
        self.changed.events.push(cue);
        Ok(())
    }
}
