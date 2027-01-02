//! What the claims of other plugins do to what a plugin's dispenser gives out.

use super::BlockState;
use super::level::Level;
use super::moving::word;
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;

impl Level<'_> {
    /// Asks what the claim `dispense` of the block at `at` does with `item` of a dispenser that
    /// faces `facing` (down, up, north, south, west, east, as 0 to 5), as the core's dispenser
    /// does. `#[orewyn::dispense_answered]` gets the answer after this call, in the same tick:
    /// used, refused or left alone.
    ///
    /// # Errors
    ///
    /// A side or an item that does not exist, a block that is not loaded, or more than 256
    /// questions in one call.
    pub fn ask_dispense(&mut self, at: BlockPos, facing: u8, item: &str) -> Result<(), Error> {
        host::ask_dispense(self.world.to_wit(), word(at), facing, item)?;
        Ok(())
    }

    /// Builds of the head `head` at the empty `at` as a dispenser does: a plugin that claims
    /// `build` of it is asked first, then the core, which makes the wither.
    /// `#[orewyn::build_answered]` gets whether something was built.
    ///
    /// # Errors
    ///
    /// A state that does not exist, a block that is not loaded, or more than 256 questions in
    /// one call.
    pub fn ask_build(&mut self, at: BlockPos, head: BlockState) -> Result<(), Error> {
        host::ask_build(self.world.to_wit(), word(at), head.0)?;
        Ok(())
    }
}
