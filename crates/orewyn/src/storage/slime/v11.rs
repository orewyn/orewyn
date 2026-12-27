//! Version 11, as `AdvancedSlimePaper` for 1.20.2 wrote it: as version 12, but the block
//! entities and the entities of a chunk are compressed, and there is no custom compound. The
//! first builds named the list of block entities `tiles`, later ones `tileEntities`.

use crate::storage::anvil::ChunkCodec;

use super::Slime;
use super::chunk::{Layout, read_body};
use super::cursor::Cursor;
use super::v12::light;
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
        packed: true,
        repeats: true,
    };
    read_body(slime, codec, input, data_version, &layout)
}
