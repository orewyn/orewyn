//! The updates, events and drops that a claim causes itself, such as while it moves blocks.

use super::BlockState;
use super::level::Level;
use super::moving::{Side, word};
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;

impl Level<'_> {
    /// Updates the six blocks around `at`, as from a block of `source`, except the one on the
    /// side `except`.
    ///
    /// # Errors
    ///
    /// A state that does not exist, or more than 32,768 writes in one call.
    pub fn update_neighbours(
        &mut self,
        at: BlockPos,
        source: BlockState,
        except: Option<Side>,
    ) -> Result<(), Error> {
        let except = except.map(|s| s as u8);
        let outdated = host::update_neighbours(self.world.to_wit(), word(at), source.0, except)?;
        self.stale(outdated);
        Ok(())
    }

    /// Updates the block at `at` itself, as from a block of `source`.
    ///
    /// # Errors
    ///
    /// As [`Self::update_neighbours`].
    pub fn notify(&mut self, at: BlockPos, source: BlockState) -> Result<(), Error> {
        let outdated = host::notify(self.world.to_wit(), word(at), source.0)?;
        self.stale(outdated);
        Ok(())
    }

    /// Tells the block at `at` to take its shape from its neighbour on `side`.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or more than 32,768 writes in one call.
    pub fn shape_update(&mut self, at: BlockPos, side: Side) -> Result<(), Error> {
        let outdated = host::shape_update(self.world.to_wit(), word(at), side as u8)?;
        self.stale(outdated);
        Ok(())
    }

    /// `state` as its neighbours would shape it at `at`. Air means that it cannot stay there.
    ///
    /// # Errors
    ///
    /// A state that does not exist.
    pub fn shaped(&mut self, at: BlockPos, state: BlockState) -> Result<BlockState, Error> {
        let shaped = host::shaped(self.world.to_wit(), word(at), state.0)?;
        Ok(BlockState(shaped))
    }

    /// Drops the loot of a block of `state` at `at`, and leaves the block there.
    ///
    /// # Errors
    ///
    /// A state that does not exist, or more than 32,768 writes in one call.
    pub fn drop_resources(&mut self, at: BlockPos, state: BlockState) -> Result<(), Error> {
        host::drop_resources(self.world.to_wit(), word(at), state.0)?;
        Ok(())
    }

    /// Raises the block event `id` of a block of `state` at `at` for the clients. They play it
    /// themselves, such as the arm of a piston. Call it before the blocks change.
    ///
    /// # Errors
    ///
    /// A state that does not exist, or more than 32,768 writes in one call.
    pub fn show_event(
        &mut self,
        at: BlockPos,
        state: BlockState,
        id: u8,
        param: u8,
    ) -> Result<(), Error> {
        host::show_event(self.world.to_wit(), word(at), state.0, id, param)?;
        Ok(())
    }

    /// Asks whether the piston at `at` can move for its block event `id`. `to` is the farthest
    /// block along its facing that the move fills or takes a block from. Ask in
    /// `#[orewyn::block_event]` before any change, and change nothing on `false`. Then a plugin
    /// watches `orewyn:block/piston` and has not decided. If nothing cancels the move, the
    /// block event runs again one tick later.
    ///
    /// # Errors
    ///
    /// A block whose block event no plugin claims, or more than 32,768 writes in one call.
    pub fn can_move(
        &mut self,
        at: BlockPos,
        id: u8,
        param: u8,
        to: BlockPos,
    ) -> Result<bool, Error> {
        let world = self.world.to_wit();
        Ok(host::can_move(world, word(at), id, param, word(to))?)
    }

    /// Whether the player of the call can change the block at `at`, which the world border
    /// and spawn protection decide. True for a dispenser. Ask it for each block of a
    /// pattern in `#[orewyn::built]` before you change any.
    ///
    /// # Errors
    ///
    /// Outside `#[orewyn::built]`.
    pub fn can_change(&self, at: BlockPos) -> Result<bool, Error> {
        Ok(host::can_change(self.world.to_wit(), word(at))?)
    }
}
