//! The content of a player file as bytes, for a store that keeps it elsewhere:
//! the cluster service.

use std::path::Path;

use uuid::Uuid;

use super::plugin_data::{set_values, values_of};
use super::{PlayerData, read, write};
use crate::error::AnvilError;
use crate::level::encode_gzip_nbt;
use crate::model::item::ItemTable;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};
use crate::world::{WorldFolder, decode_gzip_nbt};
use orewyn_storage::file::{MAX_DAT, read_within};

impl WorldFolder {
    /// Replaces a player's file with `bytes`, which name worlds.
    ///
    /// # Errors
    ///
    /// The bytes are not a player file, or the file cannot be written.
    pub fn write_player_bytes(&self, uuid: Uuid, bytes: &[u8]) -> Result<(), AnvilError> {
        let path = self.player_dat(uuid);
        let mut named = root(bytes, uuid)?;
        self.worlds.to_dimensions(&mut named);
        let bytes = &pack(&named, uuid)?;
        orewyn_storage::file::write_atomic(&path, bytes).map_err(|e| AnvilError::io(&path, e))
    }

    /// The bytes of a player's file, which name worlds, or `None` if the world has none.
    ///
    /// # Errors
    ///
    /// The file exists but cannot be read, or is not a player file.
    pub fn read_player_bytes(&self, uuid: Uuid) -> Result<Option<Vec<u8>>, AnvilError> {
        let path = self.player_dat(uuid);
        match read_within(&path, MAX_DAT) {
            Ok(bytes) => {
                let mut named = root(&bytes, uuid)?;
                self.worlds.to_worlds(&mut named);
                pack(&named, uuid).map(Some)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AnvilError::io(&path, e)),
        }
    }
}

fn name(uuid: Uuid) -> String {
    format!("the data of player {uuid}")
}

fn root(bytes: &[u8], uuid: Uuid) -> Result<NbtCompound, AnvilError> {
    decode_gzip_nbt(bytes, Path::new(&name(uuid)))
}

fn pack(root: &NbtCompound, uuid: Uuid) -> Result<Vec<u8>, AnvilError> {
    encode_gzip_nbt(root).map_err(|e| AnvilError::io(Path::new(&name(uuid)), e))
}

/// Like [`WorldFolder::read_player`](crate::WorldFolder::read_player).
///
/// # Errors
///
/// Fails if the bytes are not a player file.
pub fn decode_player(
    bytes: &[u8],
    uuid: Uuid,
    items: &ItemTable,
) -> Result<Option<PlayerData>, AnvilError> {
    Ok(read(&root(bytes, uuid)?, items))
}

/// The compound of the player file `bytes`, as network NBT.
///
/// # Errors
///
/// The bytes are not a player file.
pub fn player_file_nbt(bytes: &[u8], uuid: Uuid) -> Result<Vec<u8>, AnvilError> {
    Ok(encode_to_vec(&root(bytes, uuid)?))
}

/// `data` merged into the file `before`, whose other keys stay.
///
/// # Errors
///
/// Fails if `before` is not a player file or the result cannot be packed.
pub fn encode_player(
    before: Option<&[u8]>,
    uuid: Uuid,
    data: &PlayerData,
    data_version: i32,
) -> Result<Vec<u8>, AnvilError> {
    pack(&merged(before, uuid, data, data_version)?, uuid)
}

/// The compound that keeping `data` would write over the file `before`, as network NBT.
/// # Errors
///
/// The file `before` cannot be read.
pub fn player_nbt(
    before: Option<&[u8]>,
    uuid: Uuid,
    data: &PlayerData,
    data_version: i32,
) -> Result<Vec<u8>, AnvilError> {
    Ok(encode_to_vec(&merged(before, uuid, data, data_version)?))
}

/// The file of the compound `nbt` and the player that it holds.
/// # Errors
///
/// No player can be read from `nbt`.
pub fn player_of_nbt(
    nbt: &[u8],
    uuid: Uuid,
    items: &ItemTable,
) -> Result<(Vec<u8>, PlayerData), AnvilError> {
    let bad = |reason: String| AnvilError::Nbt {
        what: name(uuid),
        reason,
    };
    let nbt = crate::model::compound(nbt).map_err(bad)?;
    let data = read(&nbt, items).ok_or_else(|| bad("a player cannot be read from it".into()))?;
    Ok((pack(&nbt, uuid)?, data))
}

fn merged(
    before: Option<&[u8]>,
    uuid: Uuid,
    data: &PlayerData,
    data_version: i32,
) -> Result<NbtCompound, AnvilError> {
    let mut merged = before
        .map(|b| root(b, uuid))
        .transpose()?
        .unwrap_or_default();
    write(&mut merged, data, data_version);
    Ok(merged)
}

/// The values that plugins stored on the player of `bytes`.
///
/// # Errors
///
/// Fails if the bytes are not a player file.
pub fn player_values(bytes: &[u8], uuid: Uuid) -> Result<Vec<u8>, AnvilError> {
    Ok(values_of(&root(bytes, uuid)?))
}

/// `bytes` with the plugin values `values`.
///
/// # Errors
///
/// Fails if the bytes are not a player file or `values` cannot be read.
pub fn with_player_values(
    bytes: &[u8],
    uuid: Uuid,
    mut values: &[u8],
) -> Result<Vec<u8>, AnvilError> {
    let mut merged = root(bytes, uuid)?;
    set_values(&mut merged, &mut values, Path::new(&name(uuid)))?;
    pack(&merged, uuid)
}

/// What the player file of the cluster service holds besides vanilla's keys: the
/// two files that a standalone instance keeps beside it
/// ([ADR-0459](../../../../docs/adr/ADR-0459-advancements-and-statistics-in-the-player-file.md)).
#[derive(Debug, Clone, Copy)]
pub enum ProgressFile {
    /// The statistics file.
    Statistics,
    /// The advancements file.
    Advancements,
}

impl ProgressFile {
    const fn key(self) -> &'static str {
        match self {
            Self::Statistics => "orewyn:statistics",
            Self::Advancements => "orewyn:advancements",
        }
    }
}

/// The text of `file` in the player file `bytes`, if it holds one.
///
/// # Errors
///
/// Fails if the bytes are not a player file or the text is not UTF-8.
pub fn progress_text(
    bytes: &[u8],
    uuid: Uuid,
    file: ProgressFile,
) -> Result<Option<String>, AnvilError> {
    // Bytes, not an NBT string, which ends at 65535: an advancement file can be longer.
    let Some(Nbt::ByteArray(text)) = root(bytes, uuid)?.get(file.key()).cloned() else {
        return Ok(None);
    };
    let text = text.into_iter().map(i8::cast_unsigned).collect();
    String::from_utf8(text)
        .map(Some)
        .map_err(|e| AnvilError::Nbt {
            what: name(uuid),
            reason: e.to_string(),
        })
}

/// The player file `before`, or an empty one, with `text` as `file`.
///
/// # Errors
///
/// Fails if `before` is not a player file or the result cannot be packed.
pub fn with_progress_text(
    before: Option<&[u8]>,
    uuid: Uuid,
    file: ProgressFile,
    text: &str,
) -> Result<Vec<u8>, AnvilError> {
    let mut merged = before
        .map(|b| root(b, uuid))
        .transpose()?
        .unwrap_or_default();
    let text = text.bytes().map(u8::cast_signed).collect();
    merged.insert(file.key(), Nbt::ByteArray(text));
    pack(&merged, uuid)
}
