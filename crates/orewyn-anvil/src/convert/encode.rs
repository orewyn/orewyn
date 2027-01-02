//! Writing a chunk as NBT.

use orewyn_shared::world::{Chunk, ChunkPos};

use super::{
    ChunkCodec, bad, boat, entities, extras, falling, minecart, placed, plugin_data, points,
    status, stream, write_opaque,
};
use crate::dimensions::SaveWorlds;
use crate::error::AnvilError;
use crate::model::saving::Held;
use crate::wire::nbt::{tag, write_string};
use crate::wire::{Nbt, NbtCompound};

impl ChunkCodec {
    /// The NBT of a chunk as a tree, for a format that changes it before it stores it.
    ///
    /// # Errors
    ///
    /// As [`Self::encode_into`].
    pub fn encode(&self, chunk: &Chunk) -> Result<NbtCompound, AnvilError> {
        let mut bytes = Vec::new();
        let worlds = SaveWorlds::default();
        self.encode_into(chunk, &Held::default(), &worlds, |_| Ok(()), &mut bytes)?;
        NbtCompound::decode_named(&mut bytes.as_slice())
            .map(|(_, nbt)| nbt)
            .map_err(|e| bad("a chunk", e.to_string()))
    }

    /// Appends a chunk as named-root NBT to `out`. Keys that the chunk's opaque part does not
    /// hold get the defaults of a fresh vanilla chunk, and `held` replaces parts of the chunk.
    ///
    /// The small keys are a tree, which `edit` can change. The sections, ticks, heightmaps and
    /// block entities are written from the model, with the compasses of the block entities
    /// named for `worlds`.
    ///
    /// # Errors
    ///
    /// Fails if a block state or biome is not in the registries, the opaque part is not NBT, or
    /// `edit` fails.
    pub(crate) fn encode_into(
        &self,
        chunk: &Chunk,
        held: &Held,
        worlds: &SaveWorlds,
        edit: impl FnOnce(&mut NbtCompound) -> Result<(), AnvilError>,
        out: &mut Vec<u8>,
    ) -> Result<(), AnvilError> {
        let what = format!("chunk ({}, {})", chunk.pos.x, chunk.pos.z);
        let mut keys = self.keys(chunk, held, &what)?;
        let had_blending = keys.get("blending_data").is_some();
        edit(&mut keys)?;
        // What `edit` adds goes to the end.
        let late = (!had_blending)
            .then(|| keys.remove("blending_data"))
            .flatten();
        out.push(tag::COMPOUND);
        write_string("", out);
        for (name, value) in keys.iter() {
            stream::value(out, name, value);
        }
        stream::sections(out, self, chunk, &what)?;
        let ticks = held.ticks.as_ref().unwrap_or(&chunk.ticks);
        stream::ticks(out, "block_ticks", &ticks.blocks);
        stream::ticks(out, "fluid_ticks", &ticks.fluids);
        stream::heightmaps(out, &chunk.heightmaps, self.dimension);
        let mut block_entities = extras::write_block_entities(&chunk.block_entities, &what)?;
        worlds.compasses_to_dimensions(&mut block_entities);
        stream::value(out, "block_entities", &block_entities);
        if let Some(value) = late {
            stream::value(out, "blending_data", &value);
        }
        out.push(tag::END);
        Ok(())
    }

    /// Every key of the chunk that is not written straight from the model.
    fn keys(&self, chunk: &Chunk, held: &Held, what: &str) -> Result<NbtCompound, AnvilError> {
        let ChunkPos { x, z } = chunk.pos;
        chunk
            .light
            .check(chunk.sections.len())
            .map_err(|e| bad(what, e.to_string()))?;
        let mut out = NbtCompound::new()
            .with("DataVersion", Nbt::Int(self.data_version))
            .with("xPos", Nbt::Int(x))
            .with("yPos", Nbt::Int(self.dimension.min_y >> 4))
            .with("zPos", Nbt::Int(z))
            .with(
                "status",
                Nbt::String(format!("minecraft:{}", status::name(chunk.status))),
            )
            .with("isLightOn", Nbt::Byte(i8::from(chunk.light.is_lit())));
        write_opaque(&chunk.opaque, &mut out, what)?;
        if let Some(time) = held.inhabited_time {
            let time = i64::try_from(time).unwrap_or(i64::MAX);
            out.insert("InhabitedTime", Nbt::Long(time));
        }
        defaults(&mut out);
        let falling = held.falling.as_deref().or(chunk.falling.as_deref());
        falling::write(self, falling, &mut out, what)?;
        let minecarts = held.minecarts.as_deref().or(chunk.minecarts.as_deref());
        minecart::write(minecarts, &mut out, what)?;
        let boats = held.boats.as_deref().or(chunk.boats.as_deref());
        boat::write(boats, &mut out, what)?;
        placed::write(chunk.placed.as_deref().map(Vec::as_slice), &mut out, what)?;
        entities::write(chunk.entities.as_deref().map(Vec::as_slice), &mut out, what)?;
        points::write(self, chunk, &mut out);
        plugin_data::write(&chunk.data, &mut out, what)?;
        // A plugin can put a key into the opaque part that the model writes.
        for key in STREAMED {
            out.remove(key);
        }
        Ok(out)
    }
}

/// The keys that are written straight from the model.
const STREAMED: [&str; 5] = [
    "sections",
    "block_ticks",
    "fluid_ticks",
    "Heightmaps",
    "block_entities",
];

/// The keys of a fresh vanilla chunk that nothing set.
fn defaults(out: &mut NbtCompound) {
    for (key, value) in [
        ("LastUpdate", Nbt::Long(0)),
        ("InhabitedTime", Nbt::Long(0)),
        (
            "structures",
            Nbt::Compound(
                NbtCompound::new()
                    .with("starts", Nbt::Compound(NbtCompound::new()))
                    .with("References", Nbt::Compound(NbtCompound::new())),
            ),
        ),
    ] {
        if out.get(key).is_none() {
            out.insert(key, value);
        }
    }
}
