//! The chunks that the client was sent, decoded into the chunk model, so a test can ask for the
//! block, biome and light at a position.

use std::collections::BTreeMap;
use std::time::Duration;

use loam_protocol::generated::play::Clientbound;
use loam_protocol::generated::play::clientbound::LevelChunkWithLight;
use loam_protocol::generated::play::serverbound::ChunkBatchReceived;
use loam_protocol::generated::types::LightData;
use loam_protocol::{read_varint, take};
use loam_world::palette::from_wire;
use loam_world::{
    Chunk, ChunkLight, ChunkPos, ChunkSection, Dimension, Formats, HeightmapKind, Heightmaps,
    PalettedContainer, SectionLight, Status, Strategy,
};

use crate::client::TestClient;
use crate::error::ClientError;

/// The chunk rate a client asks for unless [`TestClient::set_chunk_rate`] says otherwise.
/// ponytail: a fixed rate; measure it as vanilla does when a tool needs it.
pub(crate) const CHUNK_RATE: f32 = 9.0;

/// What the client needs to know to read chunk bytes: the sizes of the registries and the height.
#[derive(Debug, Clone, Copy)]
pub struct ChunkFormat {
    /// Bits of a global block state ID.
    pub block_bits: u8,
    /// Bits of a global biome ID.
    pub biome_bits: u8,
    /// The height of the world.
    pub dimension: Dimension,
}

impl Default for ChunkFormat {
    /// The 26.4.1 overworld.
    fn default() -> Self {
        Self {
            block_bits: 15,
            biome_bits: 7,
            dimension: Dimension::OVERWORLD,
        }
    }
}

/// The chunks that the client holds.
#[derive(Debug, Default)]
pub(crate) struct View {
    pub format: ChunkFormat,
    pub center: Option<(i32, i32)>,
    pub chunks: BTreeMap<ChunkPos, Chunk>,
    pub batches: u32,
}

fn bad(what: &str) -> ClientError {
    ClientError::Unexpected(format!("chunk: {what}"))
}

fn container(input: &mut &[u8], strategy: Strategy) -> Result<PalettedContainer, ClientError> {
    let bits = *take(input, 1)?.first().ok_or_else(|| bad("no bits"))?;
    // Blocks and biomes both use a palette up to 8 bits (vanilla 26.4.1).
    let indirect = (1..=8).contains(&bits);
    let mut palette = Vec::new();
    if bits == 0 || indirect {
        let n = if bits == 0 { 1 } else { read_varint(input)? };
        for _ in 0..n {
            palette.push(u32::try_from(read_varint(input)?).map_err(|_| bad("palette"))?);
        }
    }
    let words = if bits == 0 {
        0
    } else {
        let per = 64usize
            .checked_div(usize::from(bits))
            .filter(|p| *p > 0)
            .ok_or_else(|| bad("bits per entry"))?;
        strategy.size().div_ceil(per)
    };
    let mut data = Vec::with_capacity(words);
    for _ in 0..words {
        let b = take(input, 8)?;
        data.push(u64::from_be_bytes(b.try_into().map_err(|_| bad("words"))?));
    }
    from_wire(strategy, bits, palette, data).map_err(|e| bad(&e.to_string()))
}

fn light(data: &LightData, sections: usize) -> ChunkLight {
    let layer = |mask: &loam_protocol::BitSet,
                 empty: &loam_protocol::BitSet,
                 updates: &[loam_protocol::PrefixedBytes<2048>]| {
        let bit = |m: &loam_protocol::BitSet, i: usize| {
            m.bytes().get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1)
        };
        let mut next = updates.iter();
        (0..sections + 2)
            .map(|i| {
                if bit(mask, i) {
                    next.next().map_or(SectionLight::Unlit, |b| {
                        let mut a = Box::new([0u8; 2048]);
                        a.copy_from_slice(&b[..2048.min(b.len())]);
                        SectionLight::Data(a)
                    })
                } else if bit(empty, i) {
                    SectionLight::Uniform(0)
                } else {
                    SectionLight::Unlit
                }
            })
            .collect()
    };
    ChunkLight {
        sky: layer(&data.sky_y_mask, &data.empty_sky_y_mask, &data.sky_updates),
        block: layer(
            &data.block_y_mask,
            &data.empty_block_y_mask,
            &data.block_updates,
        ),
    }
}

fn decode(p: &LevelChunkWithLight, f: ChunkFormat) -> Result<Chunk, ClientError> {
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: f.block_bits,
        },
        biomes: Strategy::Biomes {
            global_bits: f.biome_bits,
        },
    };
    let mut input: &[u8] = &p.chunk.sections;
    let mut sections = Vec::new();
    for _ in 0..f.dimension.sections() {
        take(&mut input, 4)?;
        let blocks = container(&mut input, formats.blocks)?;
        let biomes = container(&mut input, formats.biomes)?;
        sections.push(ChunkSection { blocks, biomes });
    }
    let mut heightmaps = Heightmaps::default();
    for h in p.chunk.heightmaps.iter() {
        let kind = HeightmapKind::ALL
            .into_iter()
            .find(|k| i32::from(*k as u8) == h.kind.0)
            .ok_or_else(|| bad("heightmap kind"))?;
        let words = h.data.iter().map(|w| w.cast_unsigned()).collect();
        heightmaps
            .unpack(kind, f.dimension.height, words)
            .map_err(|e| bad(&e.to_string()))?;
    }
    Ok(Chunk {
        pos: ChunkPos { x: p.x, z: p.z },
        dimension: f.dimension,
        status: Status::Full,
        light: light(&p.light, sections.len()),
        sections,
        heightmaps,
        block_entities: BTreeMap::new(),
        opaque: Vec::new(),
        formats,
    })
}

impl TestClient {
    /// Sets how chunk bytes are read: the registry sizes and the height of the world.
    pub fn expect_chunks(&mut self, format: ChunkFormat) {
        self.view.format = format;
    }

    /// Reads what a play packet means for the chunks, and answers a finished batch like the
    /// vanilla client does.
    pub(crate) async fn observe(&mut self, packet: &Clientbound) -> Result<(), ClientError> {
        match packet {
            Clientbound::LevelChunkWithLight(p) => {
                let chunk = decode(p, self.view.format)?;
                self.view.chunks.insert(chunk.pos, chunk);
            }
            Clientbound::ForgetLevelChunk(f) => {
                let low = i32::try_from(f.pos & 0xffff_ffff).unwrap_or_else(|_| {
                    i32::from_le_bytes(f.pos.to_le_bytes()[..4].try_into().unwrap_or([0; 4]))
                });
                let (x, z) = (low, i32::try_from(f.pos >> 32).unwrap_or(0));
                self.view.chunks.remove(&ChunkPos { x, z });
            }
            Clientbound::SetChunkCacheCenter(c) => self.view.center = Some((c.x.0, c.z.0)),
            Clientbound::Respawn(_) => self.view.chunks.clear(),
            Clientbound::ChunkBatchFinished(_) => {
                self.view.batches += 1;
                self.send_packet(&ChunkBatchReceived {
                    chunks_per_tick: self.chunk_rate,
                })
                .await?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Sets the chunks per tick that the client asks for after each chunk batch.
    pub const fn set_chunk_rate(&mut self, chunks_per_tick: f32) {
        self.chunk_rate = chunks_per_tick;
    }

    /// The chunks that the client holds, in position order.
    #[must_use]
    pub fn chunk_positions(&self) -> Vec<(i32, i32)> {
        self.view.chunks.keys().map(|p| (p.x, p.z)).collect()
    }

    /// The centre of the view, if the instance set one.
    #[must_use]
    pub fn view_center(&self) -> Option<(i32, i32)> {
        self.view.center
    }

    /// The block state ID at a world position, if the chunk is loaded.
    #[must_use]
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.view
            .chunks
            .get(&ChunkPos::of_block(x, z))?
            .block(x, y, z)
    }

    /// The biome ID at a world position, if the chunk is loaded.
    #[must_use]
    pub fn biome_at(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.view
            .chunks
            .get(&ChunkPos::of_block(x, z))?
            .biome(x, y, z)
    }

    /// The sky or block light at a world position, if the chunk is loaded and lit.
    #[must_use]
    pub fn light_at(&self, sky: bool, x: i32, y: i32, z: i32) -> Option<u8> {
        self.view
            .chunks
            .get(&ChunkPos::of_block(x, z))?
            .light_at(sky, x, y, z)
    }

    /// Reads play packets until the client holds at least `n` chunks. `false` when `time` ends.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn wait_for_chunks(&mut self, n: usize, time: Duration) -> Result<bool, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        while self.view.chunks.len() < n {
            match tokio::time::timeout_at(deadline, self.next_seen(Duration::from_secs(1))).await {
                Err(_) => return Ok(false),
                Ok(r) => {
                    r?;
                }
            }
        }
        Ok(true)
    }
}
