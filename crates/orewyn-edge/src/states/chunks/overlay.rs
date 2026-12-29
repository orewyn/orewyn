//! Changes of the fake blocks, over the chunks that the client holds.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::edge::context::EdgeContext;

use super::ChunkOut;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::{fakes, sign};
use crate::model::FakeBlocks;
use crate::protocol::marker;

impl ChunkOut {
    /// Fake blocks changed: the client is told of those in the chunks it has; the others
    /// follow their chunk.
    pub(super) async fn fake(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        change: FakeBlocks,
    ) -> Result<(), EdgeError> {
        self.fakes.remove(&change.cleared);
        let (held, outbox) = (&self.held, &self.outbox);
        let has =
            |at: ChunkPos| held.contains(&(at.x, at.z)) && !outbox.iter().any(|c| c.pos == at);
        let now = self.fakes.insert(change.shown, has);
        fakes::show(io, ctx.settings.blocks.as_deref(), &now).await?;
        for restored in change.restored {
            self.changed(io, ctx, &Arc::new(restored)).await?;
        }
        Ok(())
    }

    /// Opens the sign editor, once the client has the chunk of a sign that only it has.
    pub(crate) async fn editor(
        &mut self,
        io: &mut Io<marker::Play>,
        pos: [i32; 3],
        front: bool,
    ) -> Result<(), EdgeError> {
        let at = ChunkPos::of_block(pos[0], pos[2]);
        let sent = self.held.contains(&(at.x, at.z)) && !self.outbox.iter().any(|c| c.pos == at);
        if !sent && self.fakes.hides(pos) {
            self.editor = Some((pos, front));
            return Ok(());
        }
        sign::open(io, pos, front).await
    }
}
