//! What the claims of other plugins, and the mobs, take from what a plugin's dispenser gives out.

use super::BlockState;
use super::level::Level;
use super::moving::word;
use crate::BlockPos;
use crate::error::Error;
use crate::world::host::blocks::level as host;

/// A tool that a dispenser uses on the mob in front.
// closed: the contract says which of two tools with a bool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobTool {
    /// Shears.
    Shears,
    /// A brush.
    Brush,
}

impl Level<'_> {
    /// Asks the claim `dispense` of the block at `at` what it does with `item`, as the core's
    /// dispenser does. `facing` is the way your dispenser faces: down, up, north, south, west
    /// or east, as 0 to 5. `#[orewyn::dispense_answered]` gets the answer after this call, in
    /// the same tick: used, refused or left alone.
    ///
    /// # Errors
    ///
    /// A side or an item that does not exist, a block that is not loaded, or more than 256
    /// questions in one call.
    pub fn ask_dispense(&mut self, at: BlockPos, facing: u8, item: &str) -> Result<(), Error> {
        host::ask_dispense(self.world.to_wit(), word(at), facing, item)?;
        Ok(())
    }

    /// Builds of the head `head` at the empty `at`, as a dispenser does. A plugin that claims
    /// `build` of it is asked first. Then the core is asked, which makes the wither.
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

    /// Uses `tool` on what is in the block at `at`, as the core's dispenser does. Shears cut
    /// leashes, else shear the mob there. A brush brushes it. Needs the permission
    /// `host:entities/any`. `#[orewyn::mob_tool_answered]` gets the durability that the tool
    /// loses after this call, in the same tick, or `None` where it took nothing.
    ///
    /// # Errors
    ///
    /// A block that is not loaded, or more than 256 questions in one call.
    pub fn ask_mob_tool(&mut self, at: BlockPos, tool: MobTool) -> Result<(), Error> {
        let brush = tool == MobTool::Brush;
        host::ask_mob_tool(self.world.to_wit(), word(at), brush)?;
        Ok(())
    }
}
