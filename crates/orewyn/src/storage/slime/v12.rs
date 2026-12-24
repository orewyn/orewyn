//! Version 12: version 13 without the world flags and the parts that they add. The version
//! history of the format description says only that 13 added "additional world data"; no file of
//! this version was checked.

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
    read_body(slime, codec, input, data_version, 0)
}
