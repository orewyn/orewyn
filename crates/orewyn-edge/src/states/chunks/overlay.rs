//! Changes of the fake blocks, over the chunks that the client holds.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::edge::context::EdgeContext;

use super::ChunkOut;
use crate::edge::chunk_wire::block_entity_whole;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::{fakes, sign};
use crate::model::{BlockScreen, FakeBlocks};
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

    /// Shows a screen of a block.
    pub(crate) async fn block_screen(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        screen: BlockScreen,
    ) -> Result<(), EdgeError> {
        match screen {
            BlockScreen::SignEditor { pos, front } => self.editor(io, pos, front).await,
            BlockScreen::CommandBlock { pos, data } => {
                let reg = ctx.settings.blocks.as_deref();
                let packet = reg.map(|reg| block_entity_whole(&data, pos, reg));
                match packet.transpose()?.flatten() {
                    Some(packet) => io.send(&packet).await,
                    None => Ok(()),
                }
            }
        }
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
