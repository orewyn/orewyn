//! One batch of chunks, once a tick.

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::fakes;
use crate::protocol::generated::play::clientbound::{
    ChunkBatchFinished, ChunkBatchStart, ForgetLevelChunk,
};
use crate::protocol::{VarInt, marker};

use super::frame::chunk_frame;
use super::{ChunkOut, pos};

/// Room for what a batch writes around each chunk frame: the packet that makes the client
/// forget the chunk, and for one more, the two packets around the batch.
const AROUND_CHUNK: usize = 16;

impl ChunkOut {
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
        let batch: Vec<_> = std::iter::from_fn(|| self.outbox.pop()).take(n).collect();
        let frames = batch
            .iter()
            .map(|chunk| chunk_frame(ctx, chunk))
            .collect::<Result<Vec<_>, _>>()?;
        let bytes: usize = frames.iter().map(|f| f.len() + AROUND_CHUNK).sum();
        io.reserve(bytes + AROUND_CHUNK);
        io.queue(&ChunkBatchStart);
        let mut shown = Vec::new();
        for (chunk, frame) in batch.iter().zip(frames) {
            // A chunk packet leaves out the open sky, and a client keeps the light it holds
            // for a layer that is left out: a chunk that is sent again starts from nothing.
            if self.holds(chunk.pos.x, chunk.pos.z) {
                io.queue(&ForgetLevelChunk {
                    pos: pos(chunk.pos.x, chunk.pos.z),
                });
            }
            io.queue_frame(&frame);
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
