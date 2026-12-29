//! Chunks to the client: the view centre, batches paced by the client's rate, and forgetting.
//!
//! The kernel queues chunks nearest first. The edge sends them in batches between
//! `chunk_batch_start` and `chunk_batch_finished`, one batch at a time: the client answers each
//! batch with the rate it can take, as it does for a vanilla server.

use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use crate::model::{ChunkChange, PlayerCommand};
use crate::protocol::generated::play::clientbound::{
    ChunkBatchFinished, ChunkBatchStart, ForgetLevelChunk, SetChunkCacheCenter,
    SetChunkCacheRadius, SetSimulationDistance,
};
use crate::protocol::{VarInt, marker};
use orewyn_shared::world::Chunk;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::block_view;
use crate::edge::states::fakes::{self, Fakes};

mod frame;
mod overlay;

use frame::chunk_frame;

/// Chunks per tick that a client is asked to take until it says otherwise, as in vanilla.
const START_RATE: f32 = 9.0;
/// The most chunks that one batch carries.
const MAX_BATCH: f32 = 64.0;

/// What is waiting to be sent to one client, and how fast it may go.
#[derive(Debug)]
pub(crate) struct ChunkOut {
    outbox: VecDeque<Arc<Chunk>>,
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
            outbox: VecDeque::new(),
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
            self.outbox.retain(|q| q.pos != c.pos);
            self.outbox.push_back(c);
        }
    }

    /// Drops everything that waits, for a world change. The client drops what it holds.
    pub(crate) fn clear(&mut self) {
        self.outbox.clear();
        self.held.clear();
    }

    /// Takes over what the client holds, on a move that keeps it in play.
    pub(crate) fn take_over(&mut self, from: &mut Self) {
        self.held = std::mem::take(&mut from.held);
    }

    /// Makes the client forget every chunk that it holds.
    pub(crate) async fn forget_all(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        let held: Vec<_> = self.held.iter().copied().collect();
        self.forget(io, &held).await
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
            self.outbox.retain(|c| (c.pos.x, c.pos.z) != (*x, *z));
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
        let queued = self.outbox.iter_mut().find(|c| c.pos == change.chunk.pos);
        if let Some(c) = queued {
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

    /// Once a tick: sends a batch if the client has answered the last and there is room.
    pub(crate) async fn pump(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
    ) -> Result<(), EdgeError> {
        self.quota = (self.quota + self.rate).min(self.rate.max(1.0));
        if self.unacked || self.outbox.is_empty() || self.quota < 1.0 {
            return Ok(());
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the quota is below `MAX_BATCH`, so the cast cannot lose a chunk"
        )]
        let n = (self.quota.floor() as usize).min(self.outbox.len());
        io.queue(&ChunkBatchStart);
        let batch: Vec<_> = self.outbox.drain(..n).collect();
        let mut shown = Vec::new();
        for chunk in batch {
            // A chunk packet leaves out the open sky, and a client keeps the light it holds
            // for a layer that is left out: a chunk that is sent again starts from nothing.
            if self.holds(chunk.pos.x, chunk.pos.z) {
                io.queue(&ForgetLevelChunk {
                    pos: pos(chunk.pos.x, chunk.pos.z),
                });
            }
            io.queue_frame(&chunk_frame(ctx, &chunk)?);
            shown.extend(self.fakes.in_chunk(chunk.pos));
        }
        fakes::show(io, ctx.settings.blocks.as_deref(), &shown).await?;
        if let Some((pos, front)) = self.editor.take() {
            self.editor(io, pos, front).await?;
        }
        io.queue(&ChunkBatchFinished {
            batch_size: VarInt(i32::try_from(n).unwrap_or(0)),
        });
        io.flush().await?;
        #[allow(
            clippy::cast_precision_loss,
            reason = "a batch is far below 2^24 chunks"
        )]
        {
            self.quota -= n as f32;
        }
        self.unacked = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
