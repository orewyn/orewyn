//! Chunks to the client: the view centre, batches paced by the client's rate, and forgetting.
//!
//! The kernel queues chunks nearest first. The edge sends them in batches between
//! `chunk_batch_start` and `chunk_batch_finished`, one batch at a time: the client answers each
//! batch with the rate it can take, as it does for a vanilla server.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::model::{ChunkChange, PlayerCommand};
use crate::protocol::generated::play::clientbound::{
    ForgetLevelChunk, SetChunkCacheCenter, SetChunkCacheRadius, SetSimulationDistance,
};
use crate::protocol::{VarInt, marker};
use orewyn_shared::world::{Chunk, ChunkPos};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::block_view;
use crate::edge::states::fakes::{self, Fakes};

mod frame;
mod keep;
mod overlay;
mod pump;
pub(crate) mod queue;

use queue::ChunkQueue;

/// Chunks per tick that a client is asked to take until it says otherwise, as in vanilla.
const START_RATE: f32 = 9.0;
/// The most chunks that one batch carries.
const MAX_BATCH: f32 = 64.0;

/// What is waiting to be sent to one client, and how fast it may go.
#[derive(Debug)]
pub(crate) struct ChunkOut {
    outbox: ChunkQueue,
    /// The chunks that the client holds.
    held: BTreeSet<(i32, i32)>,
    /// A batch was sent and the client has not answered.
    unacked: bool,
    rate: f32,
    quota: f32,
    /// What this client shows that the world does not have.
    pub fakes: Fakes,
    /// A sign editor whose fake sign waits for its chunk.
    editor: Option<([i32; 3], bool)>,
}

impl Default for ChunkOut {
    fn default() -> Self {
        Self {
            outbox: ChunkQueue::default(),
            held: BTreeSet::new(),
            unacked: false,
            rate: START_RATE,
            quota: 0.0,
            fakes: Fakes::default(),
            editor: None,
        }
    }
}

fn pos(x: i32, z: i32) -> i64 {
    i64::from(x) & 0xffff_ffff | (i64::from(z) << 32)
}

impl ChunkOut {
    /// Runs a command of the kernel about the chunks; any other does nothing.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::ViewCenter { x, z } => self.center(io, x, z).await,
            PlayerCommand::Chunks(c) => {
                self.queue(c);
                Ok(())
            }
            PlayerCommand::Forget(gone) => self.forget(io, &gone).await,
            PlayerCommand::ViewDistance(chunks) => self.radius(io, chunks).await,
            PlayerCommand::SimulationDistance(chunks) => {
                let distance = VarInt(i32::try_from(chunks).unwrap_or(2));
                io.send(&SetSimulationDistance { distance }).await
            }
            PlayerCommand::ChunkChanged(c) => self.changed(io, ctx, &c).await,
            PlayerCommand::FakeBlocks(f) => self.fake(io, ctx, *f).await,
            PlayerCommand::Blocks(blocks) => {
                self.fakes.predicted(&blocks);
                block_view::blocks(io, &self.fakes.unhidden(&blocks)).await
            }
            PlayerCommand::BlockAck(sequence) => {
                block_view::ack(io, sequence).await?;
                let signs = self.fakes.take_resign();
                fakes::show(io, ctx.settings.blocks.as_deref(), &signs).await
            }
            _ => Ok(()),
        }
    }

    /// Queues chunks. A chunk that is queued already is replaced by the new one.
    pub(crate) fn queue(&mut self, chunks: Vec<Arc<Chunk>>) {
        for c in chunks {
            self.outbox.push(c);
        }
    }

    /// Drops everything that waits, for a world change. The client drops what it holds.
    pub(crate) fn clear(&mut self) {
        self.outbox.clear();
        self.held.clear();
    }

    /// The client answered a batch with the chunks per tick it can take.
    pub(crate) fn acked(&mut self, rate: f32) {
        self.unacked = false;
        self.rate = if rate.is_finite() {
            rate.clamp(0.01, MAX_BATCH)
        } else {
            START_RATE
        };
    }

    /// Notes that the chunk goes to the client, and says whether the client holds it already.
    fn holds(&mut self, x: i32, z: i32) -> bool {
        !self.held.insert((x, z))
    }

    /// Tells the client how many chunks around it to show.
    async fn radius(&self, io: &mut Io<marker::Play>, chunks: u32) -> Result<(), EdgeError> {
        let radius = VarInt(i32::try_from(chunks).unwrap_or(2));
        io.send(&SetChunkCacheRadius { radius }).await
    }

    /// Sets the centre of the view.
    async fn center(&mut self, io: &mut Io<marker::Play>, x: i32, z: i32) -> Result<(), EdgeError> {
        io.send(&SetChunkCacheCenter {
            x: VarInt(x),
            z: VarInt(z),
        })
        .await
    }

    /// Forgets chunks: the ones still queued are dropped, the ones that the client holds are
    /// sent as forgotten.
    async fn forget(
        &mut self,
        io: &mut Io<marker::Play>,
        gone: &[(i32, i32)],
    ) -> Result<(), EdgeError> {
        for (x, z) in gone {
            self.outbox.remove(ChunkPos { x: *x, z: *z });
            if self.held.remove(&(*x, *z)) {
                io.queue(&ForgetLevelChunk { pos: pos(*x, *z) });
            }
        }
        io.flush().await
    }

    /// Blocks of a chunk changed: a chunk that still waits is replaced, else the client is
    /// told the blocks and the light.
    async fn changed(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        change: &Arc<ChunkChange>,
    ) -> Result<(), EdgeError> {
        if let Some(c) = self.outbox.get_mut(change.chunk.pos) {
            *c = Arc::clone(&change.chunk);
            return Ok(());
        }
        let frames = if self.fakes.touches(change.chunk.pos) {
            // What this client is told differs from what the others are told.
            block_view::change_frames(ctx, &self.fakes.filter(change))?.into()
        } else {
            ctx.changes
                .frame(change, || {
                    block_view::change_frames(ctx, change).map_err(|e| e.to_string())
                })
                .map_err(EdgeError::Setup)?
        };
        io.queue_frame(&frames);
        io.flush().await
    }

    /// Whether a tick has something to do: chunks wait and the client answered the last batch.
    /// The quota does not grow meanwhile; it fills in the first tick anyway for a client that
    /// takes a chunk a tick or more.
    pub(crate) fn is_due(&self) -> bool {
        !self.unacked && !self.outbox.is_empty()
    }
}

#[cfg(test)]
mod tests;
