//! The chunks that the client was sent, decoded into the chunk model, so a test can ask for the
//! block, biome and light at a position.

pub(crate) mod block_entities;
mod decode;
mod heights;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::protocol::PrefixedBytes;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{ChunkBatchReceived, CookieResponse};
use orewyn_shared::world::{BlockRegistry, Chunk, ChunkPos, Dimension, SectionLight};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::commands::Sky;
use crate::tools::testclient::error::{ClientError, unexpected};
use decode::decode;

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
    /// The chunks around the player that the instance said the client shows.
    pub radius: Option<i32>,
    /// The same for the chunks that it simulates.
    pub simulation: Option<i32>,
    /// The item groups that the instance put on cooldown, and for how many ticks.
    pub cooldowns: BTreeMap<String, i32>,
    pub chunks: BTreeMap<ChunkPos, Chunk>,
    /// Names the blocks of states, to drop the block entity of a block that another replaced.
    pub replaced: Option<Arc<BlockRegistry>>,
    /// The dimension type names of configuration, in registry ID order.
    pub dimension_types: Vec<String>,
    /// The dimension type of the world that the client is in.
    pub dimension_type: String,
    pub batches: u32,
}

impl View {
    /// Reads the chunks of the dimension type with the registry ID `id`.
    pub(crate) fn enter(&mut self, id: i32) {
        let name = usize::try_from(id)
            .ok()
            .and_then(|i| self.dimension_types.get(i))
            .cloned()
            .unwrap_or_default();
        self.format.dimension = Dimension::vanilla(&name);
        self.dimension_type = name;
    }
}

/// Takes the light sections that an update holds.
fn merge(old: &mut [SectionLight], new: Vec<SectionLight>) {
    for (old, new) in old.iter_mut().zip(new) {
        if new != SectionLight::Unlit {
            *old = new;
        }
    }
}

impl TestClient {
    /// Reads what a play packet means for the chunks, and answers a finished batch like the
    /// vanilla client does.
    pub(crate) async fn observe(&mut self, packet: &Clientbound) -> Result<(), ClientError> {
        match packet {
            Clientbound::LevelChunkWithLight(p) => {
                let chunk = decode(p, self.view.format)?;
                self.view.chunks.insert(chunk.pos, chunk);
            }
            Clientbound::ChunksBiomes(p) => decode::biomes(p, &mut self.view)?,
            Clientbound::ForgetLevelChunk(f) => {
                self.view.chunks.remove(&decode::position(f.pos));
            }
            Clientbound::SetChunkCacheCenter(c) => self.view.center = Some((c.x.0, c.z.0)),
            Clientbound::SetChunkCacheRadius(r) => self.view.radius = Some(r.radius.0),
            // As a vanilla client: it keeps what it is given and gives it back when asked.
            Clientbound::StoreCookie(c) => {
                let data = c.payload.to_vec();
                self.cookies.insert(c.key.to_string(), data);
            }
            Clientbound::CookieRequest(c) => {
                let payload = self.cookies.get(&c.key.to_string()).cloned();
                let payload = payload
                    .map(PrefixedBytes::new)
                    .transpose()
                    .map_err(unexpected)?;
                let key = c.key.clone();
                // As the batch answer below: a failed answer must not hide what follows.
                let _ = self.send_packet(&CookieResponse { key, payload }).await;
            }
            Clientbound::Login(l) => {
                self.entity_id = Some(l.player_id);
                self.view.radius = Some(l.chunk_radius.0);
                self.entered(&l.spawn);
            }
            Clientbound::EntityEvent(e) if Some(e.entity_id) == self.entity_id => {
                // 24 to 28 tell a client its operator level, 0 to 4.
                if let Some(level @ 0..=4) = u8::try_from(e.event_id)
                    .ok()
                    .and_then(|id| id.checked_sub(24))
                {
                    self.operator_level = Some(level);
                }
            }
            // The client forgets the whole level when it goes back to configuration.
            Clientbound::StartConfiguration(_) => {
                self.view.chunks.clear();
                self.placed = crate::tools::testclient::placed::Placed::default();
            }
            Clientbound::Respawn(r) => {
                self.sky = Sky::default();
                self.view.chunks.clear();
                self.entered(&r.spawn);
            }
            Clientbound::ChunkBatchFinished(_) => {
                self.view.batches += 1;
                // As in `keep_alive_for`: a failed answer must not hide what follows.
                let _ = self
                    .send_packet(&ChunkBatchReceived {
                        chunks_per_tick: self.chunk_rate,
                    })
                    .await;
            }
            Clientbound::Commands(c) => self.learn_commands(c),
            Clientbound::SetTime(t) => {
                let day = t.clocks.first().map_or(0, |c| c.state.total_ticks.0);
                self.time = Some((t.game_time, day));
            }
            Clientbound::InitializeBorder(b) => self.border = Some(b.clone()),
            Clientbound::TickingState(t) => self.ticking.0 = Some((t.tick_rate, t.frozen)),
            Clientbound::TickingStep(t) => self.ticking.1 = Some(t.steps.0),
            Clientbound::GameEvent(e) => self.sky.hear(e.event, e.param),
            Clientbound::LightUpdate(p) => {
                let pos = ChunkPos { x: p.x.0, z: p.z.0 };
                if let Some(chunk) = self.view.chunks.get_mut(&pos) {
                    let new = decode::light(&p.light, chunk.sections.len(), false);
                    merge(&mut chunk.light.sky, new.sky);
                    merge(&mut chunk.light.block, new.block);
                }
            }
            _ => self.view.update(packet),
        }
        Ok(())
    }

    /// From now on the client drops a block entity when another block takes its place, as
    /// the vanilla client does. A change of state of the same block keeps it.
    pub fn follow_block_entities(&mut self, blocks: Arc<BlockRegistry>) {
        self.view.replaced = Some(blocks);
    }

    /// Sets the chunks per tick that the client asks for after each chunk batch.
    pub const fn set_chunk_rate(&mut self, chunks_per_tick: f32) {
        self.chunk_rate = chunks_per_tick;
    }

    /// The dimension type of the world that the client is in, such as `minecraft:the_nether`.
    #[must_use]
    pub fn dimension_type(&self) -> &str {
        &self.view.dimension_type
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

    /// The view distance that the instance last told the client.
    #[must_use]
    pub fn view_radius(&self) -> Option<i32> {
        self.view.radius
    }

    /// The chunk that holds a column, if it is loaded.
    pub(crate) fn chunk_at(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.view.chunks.get(&ChunkPos::of_block(x, z))
    }

    /// The block state ID at a world position, if the chunk is loaded.
    #[must_use]
    pub fn block_at(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.chunk_at(x, z)?.block(x, y, z)
    }

    /// The biome ID at a world position, if the chunk is loaded.
    #[must_use]
    pub fn biome_at(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.chunk_at(x, z)?.biome(x, y, z)
    }

    /// The sky or block light at a world position, if the chunk is loaded and lit.
    #[must_use]
    pub fn light_at(&self, sky: bool, x: i32, y: i32, z: i32) -> Option<u8> {
        self.chunk_at(x, z)?.light_at(sky, x, y, z)
    }

    /// Reads play packets until the client holds at least `n` chunks. `false` when `time` ends.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn wait_for_chunks(&mut self, n: usize, time: Duration) -> Result<bool, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        while self.view.chunks.len() < n {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            self.next_seen(left.min(Duration::from_secs(1))).await?;
        }
        Ok(true)
    }
}
