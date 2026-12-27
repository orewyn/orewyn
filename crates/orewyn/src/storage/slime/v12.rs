//! Version 12, as `AdvancedSlimePaper` 4.0 writes it: no world flags, so no POI and no
//! scheduled ticks, and before each of the two light arrays of a section a byte that says
//! whether it is there, block light first.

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
    let layout = Layout {
        flags: 0,
        light,
        packed: false,
        repeats: true,
    };
    read_body(slime, codec, input, data_version, &layout)
}

pub(super) fn light<'a>(input: &mut Cursor<'a>) -> Result<Light<'a>, String> {
    let block = array(input)?;
    Ok([array(input)?, block])
}

/// A light array behind its presence byte.
pub(super) fn array<'a>(input: &mut Cursor<'a>) -> Result<Option<&'a [u8]>, String> {
    match input.u8()? {
        0 => Ok(None),
        1 => input.take(LIGHT_BYTES).map(Some),
        other => Err(format!("a light array is marked {other}, not 0 or 1")),
    }
}
