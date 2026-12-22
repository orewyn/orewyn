//! Chunks to the client: the view centre, batches paced by the client's rate, and forgetting.
//!
//! The kernel queues chunks nearest first. The edge sends them in batches between
//! `chunk_batch_start` and `chunk_batch_finished`, one batch at a time: the client answers each
//! batch with the rate it can take, as it does for a vanilla server.

use std::collections::VecDeque;
use std::sync::Arc;

use loam_model::ChunkChange;
use loam_protocol::generated::play::clientbound::{
    ChunkBatchFinished, ChunkBatchStart, ForgetLevelChunk, SetChunkCacheCenter,
};
use loam_protocol::{VarInt, marker};
use loam_world::Chunk;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::block_view;

/// Chunks per tick that a client is asked to take until it says otherwise, as in vanilla.
const START_RATE: f32 = 9.0;
/// The most chunks that one batch carries.
const MAX_BATCH: f32 = 64.0;

/// What is waiting to be sent to one client, and how fast it may go.
#[derive(Debug)]
pub(crate) struct ChunkOut {
    outbox: VecDeque<Arc<Chunk>>,
    /// A batch was sent and the client has not answered.
    unacked: bool,
    rate: f32,
    quota: f32,
}

impl Default for ChunkOut {
    fn default() -> Self {
        Self {
            outbox: VecDeque::new(),
            unacked: false,
            rate: START_RATE,
            quota: 0.0,
        }
    }
}

fn pos(x: i32, z: i32) -> i64 {
    i64::from(x) & 0xffff_ffff | (i64::from(z) << 32)
}

impl ChunkOut {
    /// Queues chunks. A chunk that is queued already is replaced by the new one.
    pub(crate) fn queue(&mut self, chunks: Vec<Arc<Chunk>>) {
        for c in chunks {
            self.outbox.retain(|q| q.pos != c.pos);
            self.outbox.push_back(c);
        }
    }

    /// Drops everything that waits, for a world change.
    pub(crate) fn clear(&mut self) {
        self.outbox.clear();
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

    /// Sets the centre of the view.
    pub(crate) async fn center(
        &mut self,
        io: &mut Io<marker::Play>,
        x: i32,
        z: i32,
    ) -> Result<(), EdgeError> {
        io.send(&SetChunkCacheCenter {
            x: VarInt(x),
            z: VarInt(z),
        })
        .await
    }

    /// Forgets chunks: the ones still queued are dropped, the others are sent as forgotten.
    pub(crate) async fn forget(
        &mut self,
        io: &mut Io<marker::Play>,
        gone: &[(i32, i32)],
    ) -> Result<(), EdgeError> {
        for (x, z) in gone {
            let before = self.outbox.len();
            self.outbox.retain(|c| (c.pos.x, c.pos.z) != (*x, *z));
            if self.outbox.len() == before {
                io.send(&ForgetLevelChunk { pos: pos(*x, *z) }).await?;
            }
        }
        Ok(())
    }

    /// Blocks of a chunk changed: a chunk that still waits is replaced, else the client is
    /// told the blocks and the light.
    pub(crate) async fn changed(
        &mut self,
        io: &mut Io<marker::Play>,
        change: &ChunkChange,
    ) -> Result<(), EdgeError> {
        let queued = self.outbox.iter_mut().find(|c| c.pos == change.chunk.pos);
        match queued {
            Some(c) => {
                *c = Arc::clone(&change.chunk);
                Ok(())
            }
            None => block_view::changes(io, change).await,
        }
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
        io.send(&ChunkBatchStart).await?;
        let reg = ctx.settings.blocks.as_deref();
        let threshold = ctx
            .settings
            .compression
            .map(|t| usize::try_from(t).unwrap_or(usize::MAX));
        let packets = self
            .outbox
            .drain(..n)
            .map(|c| ctx.chunk_cache.packet(&c, reg, threshold))
            .collect::<Result<Vec<_>, _>>()?;
        io.send_framed(packets.iter().map(AsRef::as_ref)).await?;
        io.send(&ChunkBatchFinished {
            batch_size: VarInt(i32::try_from(n).unwrap_or(0)),
        })
        .await?;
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
