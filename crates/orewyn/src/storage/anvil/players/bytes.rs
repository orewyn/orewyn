//! The content of a player file as bytes, for a store that keeps it elsewhere:
//! the cluster service.

use std::path::Path;

use uuid::Uuid;

use super::plugin_data::{set_values, values_of};
use super::{PlayerData, read, write};
use crate::model::item::ItemTable;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::level::encode_gzip_nbt;
use crate::storage::anvil::world::decode_gzip_nbt;
use crate::wire::NbtCompound;

fn name(uuid: Uuid) -> String {
    format!("the data of player {uuid}")
}

fn root(bytes: &[u8], uuid: Uuid) -> Result<NbtCompound, AnvilError> {
    decode_gzip_nbt(bytes, Path::new(&name(uuid)))
}

fn pack(root: &NbtCompound, uuid: Uuid) -> Result<Vec<u8>, AnvilError> {
    encode_gzip_nbt(root).map_err(|e| AnvilError::io(Path::new(&name(uuid)), e))
}

/// Like [`WorldFolder::read_player`](crate::storage::anvil::WorldFolder::read_player).
pub(crate) fn decode_player(
    bytes: &[u8],
    uuid: Uuid,
    items: &ItemTable,
) -> Result<Option<PlayerData>, AnvilError> {
    Ok(read(&root(bytes, uuid)?, items))
}

/// `data` merged into the file `before`, whose other keys stay.
pub(crate) fn encode_player(
    before: Option<&[u8]>,
    uuid: Uuid,
    data: &PlayerData,
    data_version: i32,
) -> Result<Vec<u8>, AnvilError> {
    let mut merged = before
        .map(|b| root(b, uuid))
        .transpose()?
        .unwrap_or_default();
    write(&mut merged, data, data_version);
    pack(&merged, uuid)
}

/// The values that plugins stored on the player of `bytes`.
pub(crate) fn player_values(bytes: &[u8], uuid: Uuid) -> Result<Vec<u8>, AnvilError> {
    Ok(values_of(&root(bytes, uuid)?))
}

/// `bytes` with the plugin values `values`.
pub(crate) fn with_player_values(
    bytes: &[u8],
    uuid: Uuid,
    mut values: &[u8],
) -> Result<Vec<u8>, AnvilError> {
    let mut merged = root(bytes, uuid)?;
    set_values(&mut merged, &mut values, Path::new(&name(uuid)))?;
    pack(&merged, uuid)
}
