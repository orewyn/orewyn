//! Blocks that one player's client shows and the world does not have: previews,
//! selection outlines, private doors, sign text and break cracks.
//!
//! Nothing of the world changes: other players, plugins and the physics see the real
//! blocks. A player therefore walks on the real blocks, not on the fake ones. The
//! client stops at a fake wall. A fake floor or a fake hole disagrees with the
//! instance, which can set the player back.
//!
//! The fake blocks stay, also in a chunk that is sent again and after a change of
//! the real block. They stay until [`Ctx::clear_fake_blocks`](crate::Ctx) or
//! [`Ctx::clear_all_fake_blocks`](crate::Ctx), until the plugin stops, or until the
//! player leaves the world. At most 32768 positions show a fake block to one player.
//!
//! ```
//! use orewyn::display::{DyeColor, SignSide};
//! use orewyn::prelude::*;
//!
//! fn preview(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let glass = ctx.block_state("minecraft:glass")?;
//!     ctx.fake_blocks(player, &[([0, 70, 0], glass)])?;
//!     let sign = ctx.block_state("minecraft:oak_sign")?;
//!     let front = SignSide::new([text!("Your plot"), text!(""), text!(""), text!("")])
//!         .color(DyeColor::Red);
//!     ctx.fake_sign(player, [0, 71, 0], sign, &front, &SignSide::default())?;
//!     ctx.block_crack(player, [0, 70, 0], Some(5))?;
//!     ctx.clear_fake_blocks(player, &[[0, 70, 0], [0, 71, 0]])
//! }
//! # let _ = preview;
//! ```

#[cfg(orewyn_worlds)]
use alloc::vec::Vec;

use crate::text::Text;

/// A dye colour, such as that of a sign's letters or of a cushion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum DyeColor {
    /// White.
    White,
    /// Orange.
    Orange,
    /// Magenta.
    Magenta,
    /// Light blue.
    LightBlue,
    /// Yellow.
    Yellow,
    /// Lime.
    Lime,
    /// Pink.
    Pink,
    /// Gray.
    Gray,
    /// Light gray.
    LightGray,
    /// Cyan.
    Cyan,
    /// Purple.
    Purple,
    /// Blue.
    Blue,
    /// Brown.
    Brown,
    /// Green.
    Green,
    /// Red.
    Red,
    /// Black, as a new sign writes.
    #[default]
    Black,
}

#[cfg(orewyn_worlds)]
impl DyeColor {
    /// The colour of vanilla's number, 0 (white) to 15 (black).
    pub(crate) fn from_number(number: u8) -> Option<Self> {
        const ALL: [DyeColor; 16] = [
            DyeColor::White,
            DyeColor::Orange,
            DyeColor::Magenta,
            DyeColor::LightBlue,
            DyeColor::Yellow,
            DyeColor::Lime,
            DyeColor::Pink,
            DyeColor::Gray,
            DyeColor::LightGray,
            DyeColor::Cyan,
            DyeColor::Purple,
            DyeColor::Blue,
            DyeColor::Brown,
            DyeColor::Green,
            DyeColor::Red,
            DyeColor::Black,
        ];
        ALL.get(usize::from(number)).copied()
    }
}

/// One side of a sign: four lines, a colour and whether the letters glow.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SignSide {
    lines: [Text; 4],
    color: DyeColor,
    glowing: bool,
}

impl SignSide {
    /// A side with these lines, top first, in black.
    #[must_use]
    pub fn new(lines: [Text; 4]) -> Self {
        Self {
            lines,
            ..Self::default()
        }
    }

    /// The colour of the letters that have none of their own.
    #[must_use]
    pub const fn color(mut self, color: DyeColor) -> Self {
        self.color = color;
        self
    }

    /// Letters that glow, as with a glow ink sac.
    #[must_use]
    pub const fn glowing(mut self) -> Self {
        self.glowing = true;
        self
    }

    /// The form `host:display/write` takes.
    #[cfg(orewyn_worlds)]
    fn to_wire(&self) -> Vec<u8> {
        let mut out = Vec::from([u8::from(self.glowing), self.color as u8]);
        for line in &self.lines {
            let line = line.to_wire();
            let len = u32::try_from(line.len()).unwrap_or(u32::MAX);
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&line);
        }
        out
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::SignSide;
    use crate::BlockPos;
    use crate::blocks::BlockState;
    use crate::blocks::calls::{block_bytes, pack};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    impl Ctx {
        /// Shows `player` these blocks instead of the blocks of the world.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a state does not exist or the permission is
        /// missing.
        pub fn fake_blocks(
            &mut self,
            player: PlayerHandle,
            blocks: &[(impl Into<BlockPos> + Copy, BlockState)],
        ) -> Result<(), Error> {
            Ok(write::fake_blocks(player.to_wit(), &block_bytes(blocks))?)
        }

        /// Shows `player` a sign with these sides. `state` is a sign. To write on a
        /// real sign, give the state that it has.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the state is no sign, a line is longer than
        /// 1024 bytes or the permission is missing.
        pub fn fake_sign(
            &mut self,
            player: PlayerHandle,
            at: impl Into<BlockPos>,
            state: BlockState,
            front: &SignSide,
            back: &SignSide,
        ) -> Result<(), Error> {
            let at: BlockPos = at.into();
            let at = block_bytes(&[(at, state)]);
            let (front, back) = (front.to_wire(), back.to_wire());
            Ok(write::fake_sign(player.to_wit(), &at, &front, &back)?)
        }

        /// Takes this plugin's fake blocks at these positions away: `player` sees the
        /// real blocks again.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn clear_fake_blocks(
            &mut self,
            player: PlayerHandle,
            at: &[impl Into<BlockPos> + Copy],
        ) -> Result<(), Error> {
            Ok(write::clear_fake_blocks(player.to_wit(), &pack(at))?)
        }

        /// Takes all of this plugin's fake blocks of `player` away.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn clear_all_fake_blocks(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear_all_fake_blocks(player.to_wit())?)
        }

        /// Shows `player` the cracks of digging on a block at `stage` 0 to 9, or takes
        /// them away with `None`. The client drops them after 20 seconds.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the stage is above 9 or the permission is missing.
        pub fn block_crack(
            &mut self,
            player: PlayerHandle,
            at: impl Into<BlockPos>,
            stage: Option<u8>,
        ) -> Result<(), Error> {
            let at: BlockPos = at.into();
            if stage.is_some_and(|s| s > 9) {
                return Err(Error::new("a crack has a stage of 0 to 9"));
            }
            let stage = stage.unwrap_or(u8::MAX);
            Ok(write::block_crack(player.to_wit(), &pack(&[at]), stage)?)
        }
    }
}
