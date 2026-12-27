//! Version 13: a byte of world flags follows the world version, and a byte of section flags
//! says which light arrays follow, sky light first.

use crate::storage::anvil::ChunkCodec;
use orewyn_shared::world::LIGHT_BYTES;

use super::Slime;
use super::chunk::{Layout, Light, read_body};
use super::cursor::Cursor;
use crate::storage::whole::WorldImage;

pub(super) fn read(
    slime: &Slime,
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
) -> Result<WorldImage, String> {
    let data_version = slime.check_version(input.i32()?)?;
    let flags = input.u8()?;
    let layout = Layout {
        flags,
        light,
        packed: false,
        repeats: false,
    };
    read_body(slime, codec, input, data_version, &layout)
}

fn light<'a>(input: &mut Cursor<'a>) -> Result<Light<'a>, String> {
    let flags = input.u8()?;
    if flags > 3 {
        return Err(format!("unknown section flags {flags}"));
    }
    let mut array = |bit| match flags & bit {
        0 => Ok(None),
        _ => input.take(LIGHT_BYTES).map(Some),
    };
    Ok([array(2)?, array(1)?])
}
