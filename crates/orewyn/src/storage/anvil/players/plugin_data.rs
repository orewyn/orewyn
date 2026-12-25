//! What plugins store on a player, under `orewyn:data` of its file
//! ([ADR i1010](../../../../../../docs/adr/i1010-data-that-plugins-store-on-players.md)).
//! [`WorldFolder::write_player`] keeps the keys it does not know, so a save keeps the values.

use uuid::Uuid;

use super::super::error::AnvilError;
use super::super::level::write_gzip_nbt;
use super::super::world::{WorldFolder, read_gzip_nbt};
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const KEY: &str = "orewyn:data";

impl WorldFolder {
    /// The values that plugins stored on a player, empty when there are none; `None` when
    /// the player has no file.
    ///
    /// # Errors
    ///
    /// The file cannot be read.
    pub fn read_player_values(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, AnvilError> {
        let path = self.player_dat(uuid);
        if !path.exists() {
            return Ok(None);
        }
        let root = read_gzip_nbt(&path)?;
        let values = root.get(KEY).and_then(Nbt::as_compound);
        Ok(Some(values.map(encode_to_vec).unwrap_or_default()))
    }

    /// Writes the values of a player into its file; empty removes them.
    ///
    /// # Errors
    ///
    /// There is no file, it cannot be read or written, or `values` is not NBT.
    pub fn write_player_values(&self, uuid: Uuid, mut values: &[u8]) -> Result<(), AnvilError> {
        let path = self.player_dat(uuid);
        let mut root = read_gzip_nbt(&path)?;
        if values.is_empty() {
            root.remove(KEY);
        } else {
            let values = NbtCompound::decode_stored(&mut values).map_err(|e| AnvilError::Nbt {
                what: path.display().to_string(),
                reason: e.to_string(),
            })?;
            root.insert(KEY, Nbt::Compound(values));
        }
        write_gzip_nbt(&path, &root)
    }
}
