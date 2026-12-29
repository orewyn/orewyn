//! Reading a chunk out of a folder of region files, and what needs one file held for it.

use super::open::lock;
use super::{Regions, split};
use crate::error::AnvilError;
use crate::upgrade::Backup;
use crate::wire::NbtCompound;

impl Regions {
    /// The chunk's NBT, or `None` if it is not stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file or the chunk is invalid.
    pub fn read_nbt(&self, cx: i32, cz: i32) -> Result<Option<NbtCompound>, AnvilError> {
        let (key, x, z) = split(cx, cz);
        let Some(file) = self.file(key, false)? else {
            return Ok(None);
        };
        let (packed, what) = {
            let mut file = lock(&file);
            let Some(packed) = file.read_packed(x, z)? else {
                return Ok(None);
            };
            (packed, file.chunk_name(x, z))
        };
        let bytes = packed.unpack(&what)?;
        NbtCompound::decode_named(&mut bytes.as_slice())
            .map(|(_, nbt)| Some(nbt))
            .map_err(|e| AnvilError::Nbt {
                what,
                reason: e.to_string(),
            })
    }

    /// Copies the region file of a chunk to `backup`, while no thread writes it.
    pub(crate) fn keep(&self, cx: i32, cz: i32, backup: &Backup) -> Result<(), AnvilError> {
        let (key, ..) = split(cx, cz);
        let file = self.file(key, false)?;
        let _held = file.as_deref().map(lock);
        backup.keep(&self.path(key))
    }

    /// The region file of a chunk, for a test to hold as a thread that uses it does.
    #[cfg(test)]
    pub(crate) fn hold(&self, cx: i32, cz: i32) -> super::open::Shared {
        let (key, ..) = split(cx, cz);
        std::fs::create_dir_all(&self.dir).expect("the folder is made");
        self.file(key, true)
            .expect("the file opens")
            .expect("the folder can be written")
    }
}
