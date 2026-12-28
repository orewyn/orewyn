//! Writing worlds (`host:storage/write`): save now, write stored chunks, and export to
//! another format. Needs the permission `host:storage/write` and a world-aware plugin world.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! fn back_up(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.save_world(world)?;
//!     ctx.export_world(world, ExportFormat::Polar, "exports/lobby.polar", None)
//! }
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # const _: fn(&mut Ctx, WorldHandle) -> Result<(), Error> = back_up;
//! ```

/// The format of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportFormat {
    /// A vanilla world folder.
    Anvil,
    /// One Polar file.
    Polar,
    /// One Slime file.
    Slime,
    /// A Sponge schematic (`.schem`) of a box.
    Schem,
}

impl ExportFormat {
    /// The name that the host knows the format by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Anvil => "anvil",
            Self::Polar => "polar",
            Self::Slime => "slime",
            Self::Schem => "schem",
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::ExportFormat;
    use crate::BlockPos;
    use crate::blocks::BlockState;
    use crate::blocks::calls::block_bytes;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::storage::write as storage;

    impl Ctx {
        /// Writes the changed chunks of a world to its storage at the end of the tick.
        ///
        /// # Errors
        ///
        /// When the world is never written: temporary, read-only or without storage.
        pub fn save_world(&mut self, world: WorldHandle) -> Result<(), Error> {
            Ok(storage::save_world(world.to_wit())?)
        }

        /// As [`Ctx::set_blocks`], and the blocks also reach stored chunks that are not
        /// loaded, at most 64 chunks in one tick.
        ///
        /// # Errors
        ///
        /// When the world is never written, or a limit is passed.
        pub fn set_stored_blocks(
            &mut self,
            world: WorldHandle,
            blocks: &[(impl Into<BlockPos> + Copy, BlockState)],
            updates: bool,
        ) -> Result<(), Error> {
            Ok(storage::set_stored_blocks(
                world.to_wit(),
                &block_bytes(blocks),
                updates,
            )?)
        }

        /// Exports a world to `path`, a new file or folder under `exports/`. `region`
        /// is two corners, both included. A schematic needs it, and the other formats take the
        /// whole world without it. It runs beside the tick: ask [`Ctx::export_status`].
        ///
        /// # Errors
        ///
        /// When the path must not be written, or an export of this plugin still runs.
        pub fn export_world(
            &mut self,
            world: WorldHandle,
            format: ExportFormat,
            path: &str,
            region: Option<(BlockPos, BlockPos)>,
        ) -> Result<(), Error> {
            let bytes: Vec<u8> = region
                .into_iter()
                .flat_map(|(a, b)| [a, b])
                .flat_map(<[i32; 3]>::from)
                .flat_map(i32::to_le_bytes)
                .collect();
            Ok(storage::export_world(
                world.to_wit(),
                format.name(),
                path,
                &bytes,
            )?)
        }

        /// `false` while the export to `path` runs, `true` once it is written.
        ///
        /// # Errors
        ///
        /// Why it failed, or that this plugin has no export to `path`.
        pub fn export_status(&mut self, path: &str) -> Result<bool, Error> {
            Ok(storage::export_status(path)?)
        }
    }
}
