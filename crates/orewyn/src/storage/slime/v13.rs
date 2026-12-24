//! Version 13: a byte of world flags follows the world version.

use crate::storage::anvil::ChunkCodec;

use super::Slime;
use super::chunk::read_body;
use super::cursor::Cursor;
use crate::storage::whole::WorldImage;

pub(super) fn read(
    slime: &Slime,
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
) -> Result<WorldImage, String> {
    let data_version = slime.check_version(input.i32()?)?;
    let flags = input.u8()?;
    read_body(slime, codec, input, data_version, flags)
}
