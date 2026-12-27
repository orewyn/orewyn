//! Version 10, as `SlimeWorldManager` for 1.19 and `AdvancedSlimePaper` for 1.20 wrote it: the
//! chunks, then the block entities and the entities of the whole world, then the extra compound.

use crate::storage::anvil::ChunkCodec;
use crate::wire::Nbt;

use super::chunk::{Layout, chunk_nbt, decode, insert, section_count};
use super::cursor::Cursor;
use super::lists::Lists;
use super::sections::{add_sections, read_sections};
use super::v12::light;
use super::{MAX_CHUNKS, Slime};
use crate::storage::whole::WorldImage;

pub(super) fn read(
    slime: &Slime,
    codec: &ChunkCodec,
    input: &mut Cursor<'_>,
) -> Result<WorldImage, String> {
    let data_version = slime.check_version(input.i32()?)?;
    let data = input.zstd("the chunks")?;
    let mut lists = Lists::default();
    lists.read_block_entities(input)?;
    lists.read_entities(input)?;
    let mut image = WorldImage {
        user: input.zstd("the world's extra data")?,
        ..WorldImage::default()
    };
    let layout = Layout {
        flags: 0,
        light,
        packed: false,
        repeats: true,
    };
    let min = codec.dimension.min_y >> 4;
    let mut chunks = Cursor::new(&data);
    for _ in 0..chunks.size(MAX_CHUNKS, "the chunk count")? {
        let (x, z) = (chunks.i32()?, chunks.i32()?);
        let heightmaps = chunks.compound("the heightmaps")?;
        let count = section_count(codec, &mut chunks, (x, z))?;
        let mut nbt = chunk_nbt(codec, x, z);
        let sections = read_sections(&mut chunks, count, min, &layout)?;
        add_sections(&mut nbt, sections, min)?;
        if let Some(maps) = heightmaps {
            nbt.insert("Heightmaps", Nbt::Compound(maps));
        }
        lists.put(x, z, &mut nbt)?;
        insert(&mut image, decode(slime, codec, nbt, data_version)?)?;
    }
    // The chunks that the tool appended again stay unread.
    Ok(image)
}
